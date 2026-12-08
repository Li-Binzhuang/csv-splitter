// Packing fifty volumes is one long request: the server streams the archive while it is
// still producing the volumes, so the user watches a frozen button unless we report the
// bytes as they arrive — and can stop them, because "cancel" is the only escape from a
// 300 MB download started by accident.

import { crc32 } from "./zipexport.ts";

export interface ZipProgress {
  /** Bytes received so far. */
  received: number;
  /** Total bytes, when the server said so. */
  total: number | null;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = value >= 100 || unit === 0 ? 0 : 1;
  return `${value.toFixed(digits)} ${units[unit]}`;
}

/** 0–100, or null when the server never said how big the archive is. */
export function zipPercent(progress: ZipProgress): number | null {
  if (!progress.total || progress.total <= 0) return null;
  const ratio = (progress.received / progress.total) * 100;
  return Math.max(0, Math.min(100, Math.round(ratio)));
}

/** One line for the dialog: what is happening, and how far along it is. */
export function zipStatusText(progress: ZipProgress, done = false, parts?: number): string {
  const percent = zipPercent(progress);
  // "正在打包…" says nothing about how much is left to *wait for*. The archive holds a
  // known number of volumes — the number the user picked in the dialog — so name it when
  // the caller knows it, and keep the old wording when it does not.
  const scope = parts && parts > 0 ? ` ${parts} 卷` : "";
  if (done) {
    const size = progress.total ? formatBytes(progress.total) : formatBytes(progress.received);
    return scope ? `已打包${scope}（${size}）` : `已打包完成（${size}）`;
  }
  if (percent === null) return `正在打包${scope}…已接收 ${formatBytes(progress.received)}`;
  return `正在打包${scope}…${percent}%（${formatBytes(progress.received)} / ${formatBytes(progress.total ?? 0)}）`;
}

/**
 * What to ask for when resuming a cancelled or broken download.
 *
 * The archive endpoint honours `Range` (206 + Content-Range), so the bytes already on
 * disk do not have to be thrown away: ask for the rest and append. Null means "start at
 * zero" — nothing received yet, or the server never told us how big the file is (without
 * a total there is no way to know whether the tail is what we are missing).
 */
export function rangeHeader(progress: ZipProgress): string | null {
  if (!Number.isFinite(progress.received) || progress.received <= 0) return null;
  // The total is *not* required. A cross-origin response may hide Content-Length (CORS
  // only exposes it when the server says so), and waiting for a number we may never get
  // turns every resume into a silent full re-download — which looks like it worked.
  if (progress.total && progress.received >= progress.total) return null;
  return `bytes=${Math.floor(progress.received)}-`;
}

/**
 * How to stitch the response onto what we already have.
 *
 * 206 means the server gave us exactly the tail: append. 200 means it ignored the range
 * and sent the whole file again: throw the partial bytes away, or the archive is corrupt.
 */
export function resumeOffset(status: number, received: number): number {
  if (status === 206) return Math.max(0, Math.floor(received));
  return 0;
}

/** Inflate a deflate-raw stream; null when the bytes are not a valid stream. */
async function inflateRaw(payload: Uint8Array): Promise<Uint8Array | null> {
  try {
    const stream = new Blob([payload as BlobPart]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
    const buffer = await new Response(stream).arrayBuffer();
    return new Uint8Array(buffer);
  } catch {
    return null;
  }
}

/** Read the ZIP64 extended-information field (id 0x0001) for the values it carries. */
function zip64Values(extra: Uint8Array, need: { uncompressed: boolean; compressed: boolean; offset: boolean }): {
  uncompressed?: number;
  compressed?: number;
  offset?: number;
} {
  const view = new DataView(extra.buffer, extra.byteOffset, extra.byteLength);
  let at = 0;
  while (at + 4 <= extra.length) {
    const id = view.getUint16(at, true);
    const size = view.getUint16(at + 2, true);
    if (id === 0x0001) {
      let cursor = at + 4;
      const out: { uncompressed?: number; compressed?: number; offset?: number } = {};
      const read = (): number => {
        const low = view.getUint32(cursor, true);
        const high = view.getUint32(cursor + 4, true);
        cursor += 8;
        return high * 0x1_0000_0000 + low;
      };
      if (need.uncompressed) out.uncompressed = read();
      if (need.compressed) out.compressed = read();
      if (need.offset) out.offset = read();
      return out;
    }
    at += 4 + size;
  }
  return {};
}

/** Byte range of one entry's data plus the CRC the directory promises. */
function entryFacts(
  bytes: Uint8Array,
  view: DataView,
  centralAt: number,
): { name: string; crc: number; start: number; size: number } | string {
  const nameLength = view.getUint16(centralAt + 28, true);
  const extraLength = view.getUint16(centralAt + 30, true);
  const name = new TextDecoder().decode(bytes.subarray(centralAt + 46, centralAt + 46 + nameLength));
  const crc = view.getUint32(centralAt + 16, true);
  let compressed = view.getUint32(centralAt + 20, true);
  let uncompressed = view.getUint32(centralAt + 24, true);
  let localOffset = view.getUint32(centralAt + 42, true);
  // ZIP64: the classic fields hold 0xFFFFFFFF and the real numbers live in the extra field.
  if (compressed === 0xffffffff || uncompressed === 0xffffffff || localOffset === 0xffffffff) {
    const extra = bytes.subarray(centralAt + 46 + nameLength, centralAt + 46 + nameLength + extraLength);
    const wide = zip64Values(extra, {
      uncompressed: uncompressed === 0xffffffff,
      compressed: compressed === 0xffffffff,
      offset: localOffset === 0xffffffff,
    });
    if (wide.compressed !== undefined) compressed = wide.compressed;
    if (wide.uncompressed !== undefined) uncompressed = wide.uncompressed;
    if (wide.offset !== undefined) localOffset = wide.offset;
  }
  if (localOffset + 30 > bytes.length || view.getUint32(localOffset, true) !== 0x04034b50) {
    return `条目 ${name} 的本地头不在文件里`;
  }
  const localName = view.getUint16(localOffset + 26, true);
  const localExtra = view.getUint16(localOffset + 28, true);
  const start = localOffset + 30 + localName + localExtra;
  if (start + compressed > bytes.length) return `条目 ${name} 的数据超出文件末尾`;
  return { name, crc, start, size: compressed };
}

/**
 * Check a stitched archive before handing it to the user.
 *
 * A resume joins two server generations. If the sheet changed in between, the second half
 * no longer matches the first and the file is quietly broken — the kind of damage nobody
 * notices until the spreadsheet is opened. Walking the central directory and re-computing
 * each entry's CRC is the only honest test available in a browser.
 *
 * Returns the first problem as a sentence, or null when the archive is sound.
 */
export async function verifyZip(bytes: Uint8Array): Promise<string | null> {
  if (bytes.length < 22) return "文件太小，不是完整的 zip";
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let eocd = -1;
  const lowest = Math.max(0, bytes.length - 22 - 0xffff);
  for (let at = bytes.length - 22; at >= lowest; at -= 1) {
    if (view.getUint32(at, true) === 0x06054b50) {
      eocd = at;
      break;
    }
  }
  if (eocd < 0) return "找不到 zip 目录（文件可能被截断）";
  const count = view.getUint16(eocd + 10, true);
  const size = view.getUint32(eocd + 12, true);
  const directoryStart = view.getUint32(eocd + 16, true);
  if (directoryStart + size > bytes.length) return "目录越过了文件末尾（文件被截断）";
  let at = directoryStart;
  for (let index = 0; index < count; index += 1) {
    if (at + 46 > bytes.length || view.getUint32(at, true) !== 0x02014b50) {
      return `第 ${index + 1} 个目录项坏了`;
    }
    const facts = entryFacts(bytes, view, at);
    if (typeof facts === "string") return facts;
    const payload = bytes.subarray(facts.start, facts.start + facts.size);
    const method = view.getUint16(at + 10, true);
    // Deflate entries store the CRC of the *uncompressed* bytes, so a stored-CRC check
    // alone would report a false alarm on every real archive the server writes.
    const plain = method === 0 ? payload : await inflateRaw(payload);
    if (!plain) return `条目 ${facts.name} 解压失败（压缩包不完整）`;
    if (crc32(plain) !== facts.crc) {
      return `条目 ${facts.name} 校验失败（两次下载的内容不一致）`;
    }
    const nameLength = view.getUint16(at + 28, true);
    const extraLength = view.getUint16(at + 30, true);
    const commentLength = view.getUint16(at + 32, true);
    at += 46 + nameLength + extraLength + commentLength;
  }
  return null;
}

export interface ZipMember {
  name: string;
  /** The entry's bytes after inflation — the CSV a user would get by unpacking. */
  data: Uint8Array;
}

/**
 * Unpack an archive into its members.
 *
 * `verifyZip` only answers "is this sound?", which is the right question for a resumed
 * download and the wrong one for a test: it cannot say *which* volumes arrived or what
 * they hold. Walking the same central directory and returning the bodies lets a check
 * compare the archive against the per-volume downloads byte for byte.
 *
 * Throws a sentence (not a bare exception) on a truncated or malformed archive, because
 * every caller so far shows it to a person.
 */
export async function zipMembers(bytes: Uint8Array): Promise<ZipMember[]> {
  if (bytes.length < 22) throw new Error("文件太小，不是完整的 zip");
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let eocd = -1;
  const lowest = Math.max(0, bytes.length - 22 - 0xffff);
  for (let at = bytes.length - 22; at >= lowest; at -= 1) {
    if (view.getUint32(at, true) === 0x06054b50) {
      eocd = at;
      break;
    }
  }
  if (eocd < 0) throw new Error("找不到 zip 目录（文件可能被截断）");
  const count = view.getUint16(eocd + 10, true);
  const size = view.getUint32(eocd + 12, true);
  const directoryStart = view.getUint32(eocd + 16, true);
  if (directoryStart + size > bytes.length) throw new Error("目录越过了文件末尾（文件被截断）");
  const members: ZipMember[] = [];
  let at = directoryStart;
  for (let index = 0; index < count; index += 1) {
    if (at + 46 > bytes.length || view.getUint32(at, true) !== 0x02014b50) {
      throw new Error(`第 ${index + 1} 个目录项坏了`);
    }
    const facts = entryFacts(bytes, view, at);
    if (typeof facts === "string") throw new Error(facts);
    const payload = bytes.subarray(facts.start, facts.start + facts.size);
    const method = view.getUint16(at + 10, true);
    const plain = method === 0 ? payload : await inflateRaw(payload);
    if (!plain) throw new Error(`条目 ${facts.name} 解压失败（压缩包不完整）`);
    members.push({ name: facts.name, data: plain });
    const nameLength = view.getUint16(at + 28, true);
    const extraLength = view.getUint16(at + 30, true);
    const commentLength = view.getUint16(at + 32, true);
    at += 46 + nameLength + extraLength + commentLength;
  }
  return members;
}

/**
 * What to tell someone whose resumed archive turned out unusable.
 *
 * The bytes were kept on purpose, so a bare "please start over" hides the real question:
 * why did the half we already had stop matching? Almost always the sheet changed between
 * the two attempts (an edit applied, a file replaced), which is worth saying out loud —
 * otherwise the same failure looks random the next time.
 */
export function resumeFailureText(detail: string): string {
  const reason = detail.trim() || "内容对不上";
  return `已下载的部分不能拼了：${reason}。两次之间这张表被改过，请从头重下一次。`;
}

/**
 * The file name the server already chose, when it sent one.
 *
 * The download endpoint owns the name (it is the one that knows the volume count and the
 * date, and non-ASCII names travel percent-encoded in RFC 5987's `filename*`). Preferring
 * the header keeps one naming rule in one place instead of two that drift.
 */
export function filenameFromDisposition(header: string | null): string | null {
  if (!header) return null;
  const extended = header.match(/filename\*\s*=\s*UTF-8''([^;]+)/i);
  if (extended) {
    try {
      const decoded = decodeURIComponent(extended[1].trim().replace(/^"|"$/g, ""));
      if (decoded) return decoded;
    } catch {
      // A malformed escape is not worth failing the download over; fall through.
    }
  }
  const plain = header.match(/filename\s*=\s*"?([^";]+)"?/i);
  return plain ? plain[1].trim() : null;
}

/**
 * Are these the same bytes, exactly?
 *
 * "Same size" is not the same archive: two volumes can both be 5.5 MB and differ in one
 * field. Comparisons here run between a member inside the archive, the per-volume
 * download and what the browser actually saved, so a missing side must answer false
 * rather than throw — a dropped volume is a mismatch, not a crash.
 */
export function bytesEqual(left: Uint8Array | null | undefined, right: Uint8Array | null | undefined): boolean {
  if (!left || !right || left.length !== right.length) return false;
  for (let index = 0; index < left.length; index += 1) {
    if (left[index] !== right[index]) return false;
  }
  return true;
}
