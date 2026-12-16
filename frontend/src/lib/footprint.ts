// 「csvx 在用户的目录里留下了什么」——只分类，不删除。
//
// 用户用到第三天，目录里会出现一堆他不敢删、也不知道能不能删的文件：
// `x.csv.idx`（行索引）、`x.csv.journal`（编辑记录，删了丢编辑）、`utf8-<时间戳>/`（批量转换产物）、
// `x.deduped.csv`（去重结果）……这份清单要把它们分成三类，并**说清哪些绝不能列进可删**。

export type FootprintBucket = "original" | "generated" | "unknown";

export interface FootprintItem {
  /** 目录里的相对路径。 */
  path: string;
  bucket: FootprintBucket;
  /** 它是谁生成的、能不能删——一句话。 */
  note: string;
  bytes: number;
  /** 改于什么时候（毫秒）；后端没给就留空，界面上不编一个时间出来。 */
  modified?: number;
}

export interface FootprintInput {
  path: string;
  bytes: number;
  modified?: number;
}

/** 按名字判断它是谁留下的。顺序很重要：先认 sidecar，再认产物目录，最后剩下来的都算原文件。 */
export function classify(path: string): { bucket: FootprintBucket; note: string } {
  const name = path.split("/").pop() ?? path;

  // ① sidecar：都由 csvx 写，但不是「用户想删的东西」——删掉的后果各不相同。
  if (/\.journal(\.redo)?$/.test(name)) {
    // 实测（12-15）：删掉 journal 后同一格从 999 变回磁盘上的 20——它不是「历史」，是**编辑的唯一存放处**。
    return { bucket: "generated", note: "编辑记录（journal）。删掉会丢编辑本身，绝不能删" };
  }
  if (/\.journal\.bak-|\.journal\.tmp-|\.part-transcode$/.test(name)) {
    return { bucket: "generated", note: "csvx 的临时/备份文件，可以删" };
  }
  if (name.endsWith(".idx")) return { bucket: "generated", note: "行索引，删掉只是下次重扫慢一点" };
  if (name.endsWith(".parquet")) return { bucket: "generated", note: "列式缓存，删掉只是下次要重建" };

  // ② 批量转换写出的新目录（`utf8-<时间戳>/`）
  if (/^utf8-\d{8}-\d{6}(-r\d+)?\/./.test(path)) {
    return { bucket: "generated", note: "批量转换的产物（新编码的副本），原文件没动，可以删" };
  }
  // ③ 各种「结果表」：名字里带功能后缀
  if (/\.(deduped|lookup|split|partition)\.csv$/i.test(name) || /-(deduped|lookup)\.csv$/i.test(name)) {
    return { bucket: "generated", note: "csvx 生成的结果表，可以删（原文件没动）" };
  }
  // ④ 我们自己造的示例数据
  if (path === "demo/orders.csv" || name === "orders.csv" && /demo\//.test(path)) {
    return { bucket: "generated", note: "csvx 造的示例表（demo），可以删" };
  }
  // ⑤ 认不出来 → 不确定：**绝不默认可删**，也绝不默认是原文件。
  const looksGenerated = /^\..*\.tmp/.test(name) || name.endsWith(".tmp");
  if (looksGenerated) return { bucket: "unknown", note: "临时文件，但看不出是谁写的——先别删" };
  return { bucket: "original", note: "你自己的文件（csvx 不写它）" };
}

/** 面板里三类各自的顺序：**先摆 csvx 留下的**（用户开这个面板就是为了看它们），最后一类才是自己的文件。 */
const BUCKET_ORDER: Record<FootprintBucket, number> = { generated: 0, unknown: 1, original: 2 };

/** 整个目录的分类结果 + 三类合计。原文件**永远**不进可删那一栏。 */
export function footprint(items: readonly FootprintInput[]): {
  items: FootprintItem[];
  original: number;
  deletable: number;
  unknown: number;
  bytesGenerated: number;
  /**
   * 其中**删掉不丢数据**的那些（`.idx` / `.parquet` / 产物目录 / 结果表）的字节数。
   * `*.journal` 不算进来：它也是 csvx 生成的，但删了会丢编辑历史——把它的字节算进
   * 「可以删」等于让用户以为删了没事（这条留待白天判断要不要单独一档，见 progress 的 O56）。
   */
  bytesRemovable: number;
} {
  const classified = items
    .map((item) => ({ ...item, ...classify(item.path) }))
    // 后端按目录顺序返回（`read_dir` 顺序随文件系统变），同一份目录两次打开能排出两种次序；
    // 这里按「类别 → 名字」定死，用户才能两次对照着看。
    .sort(
      (a, b) =>
        BUCKET_ORDER[a.bucket] - BUCKET_ORDER[b.bucket] ||
        a.path.localeCompare(b.path, "en"),
    );
  return {
    items: classified,
    original: classified.filter((item) => item.bucket === "original").length,
    deletable: classified.filter((item) => item.bucket === "generated").length,
    unknown: classified.filter((item) => item.bucket === "unknown").length,
    bytesGenerated: classified
      .filter((item) => item.bucket !== "original")
      .reduce((sum, item) => sum + item.bytes, 0),
    bytesRemovable: classified
      .filter((item) => item.bucket === "generated" && !LOSES_HISTORY.test(item.path))
      .reduce((sum, item) => sum + item.bytes, 0),
  };
}

/** 删了会丢东西的生成物：编辑记录与它的重做链。不能算进「可以删」。 */
const LOSES_HISTORY = /\.journal(\.redo)?$/;

/** 面板顶部那条结论。**读失败时绝不能说「这个目录是空的」**——那等于替用户确认一件我们根本没看到的事。 */
export function footprintHeadline(summary: ReturnType<typeof footprint>, error = ""): string {
  if (error) return "没能读出这个目录里有什么；下面那句「空的」不算数，请看错误";
  return footprintSentence(summary);
}

/** 界面上那一行结论：空目录、没有生成物、有生成物三种说法。 */
export function footprintSentence(summary: ReturnType<typeof footprint>): string {
  if (summary.items.length === 0) return "这个目录是空的：csvx 还什么都没留下";
  if (summary.deletable === 0 && summary.unknown === 0) {
    return `${summary.items.length} 个文件，都是你自己的；csvx 没有在这里留下任何东西`;
  }
  const parts = [`${summary.deletable} 个由 csvx 生成，共 ${formatBytes(summary.bytesGenerated)}`];
  // 有编辑记录时，生成物的总字节会大于「删了不影响的字节」——这两个数字差在哪里必须说出来。
  if (summary.bytesRemovable < summary.bytesGenerated) {
    parts.push(`其中 ${formatBytes(summary.bytesRemovable)} 删掉不影响数据（编辑记录不算在内）`);
  }
  if (summary.unknown > 0) parts.push(`${summary.unknown} 个看不出是谁写的（先别删）`);
  parts.push(`${summary.original} 个是你自己的文件，不在可删列表里`);
  return parts.join("；");
}

/** 表里那三段：类别 + 这一段的标题 + 段内条目。用户不必逐行读备注才知道哪几行是自己的。 */
export interface FootprintSection {
  bucket: FootprintBucket;
  label: string;
  items: FootprintItem[];
}

const BUCKET_LABEL: Record<FootprintBucket, string> = {
  generated: "csvx 留下的",
  unknown: "看不出是谁写的",
  original: "你自己的文件",
};

/** 表格一次最多画多少行：后端最多返回 5000 条，全画出来会把页面拖死（大目录没实测过）。 */
export const FOOTPRINT_ROWS = 200;

/** 只画前 `limit` 行，外加「还有几条没画」——绝不悄悄截断（数不出来就是数不出来）。 */
export function footprintWindow(
  items: readonly FootprintItem[],
  limit = FOOTPRINT_ROWS,
): { shown: FootprintItem[]; hidden: number } {
  const shown = items.slice(0, limit);
  return { shown, hidden: items.length - shown.length };
}

/**
 * 重读之后「第几行」还是不是同一行——只比文件名的先后，不比大小和时间。
 *
 * 清单是按「类别 → 名字」定死排序的（见 `footprint()`），所以同一个目录重读两次必然同名同序：
 * 那种情况不该动用户的阅读位置。只有目录真的变了（多了、少了、改名、换了类别）次序才会变，
 * 那时滚回顶部才有意义——旧位置已经不再是同一份清单里的那一行。
 */
export function footprintListChanged(before: readonly string[], after: readonly string[]): boolean {
  if (before.length !== after.length) return true;
  return before.some((path, index) => path !== after[index]);
}

/** 截断时那一句；没截断返回空串（不额外啰嗦）。 */
export function footprintHiddenNote(hidden: number): string {
  if (hidden <= 0) return "";
  return `还有 ${hidden} 条没画出来（只画了前 ${FOOTPRINT_ROWS} 条，按上面这个次序）`;
}

export function footprintSections(items: readonly FootprintItem[]): FootprintSection[] {
  const order: FootprintBucket[] = ["generated", "unknown", "original"];
  return order
    .map((bucket) => ({
      bucket,
      label: BUCKET_LABEL[bucket],
      items: items.filter((item) => item.bucket === bucket),
    }))
    // 空的那一段整段不画：没有生成物时不该出现一个空标题。
    .filter((section) => section.items.length > 0);
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(value >= 100 ? 0 : 1)} ${units[unit]}`;
}

/**
 * 「改于什么时候」那一列。远近说法和「目录体检」保持一致：
 * 同一个目录在两个面板里，时间不该有两种读法（12-15 实测：面板只说合计字节、体检那边目录名带秒）。
 * 后端没给时间就返回空串——**绝不编造一个时间**。
 */
/**
 * 「这份清单是什么时候读回来的」——和每一行的「改于」不是一回事：
 * 「改于」说的是文件本身，这里说的是屏幕上这一屏是什么时候拿到的。
 * 没读过（0 / NaN）就返回空串，不编造。
 */
export function footprintReadAt(readAt: number | undefined, now: number): string {
  if (!readAt || !Number.isFinite(readAt) || readAt <= 0) return "";
  const then = new Date(readAt);
  const clock = `${String(then.getHours()).padStart(2, "0")}:${String(then.getMinutes()).padStart(2, "0")}`;
  const dayOf = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  const say =
    dayOf(then) === dayOf(new Date(now))
      ? `这份清单读于 ${clock}`
      : `这份清单读于 ${then.getMonth() + 1}月${then.getDate()}日 ${clock}`;
  // 面板开着不点重读时，这句话会永远停在同一个时刻——只看"14:32"看不出它已经是半小时前的。
  // 超过一分钟就把这句话自己的年龄也说出来，和每行「改于」用同一套说法（都按同一个"现在"算）。
  const ago = now - readAt;
  if (ago < 60_000) return say;
  if (ago < 3_600_000) return `${say}（${Math.floor(ago / 60_000)} 分钟前）`;
  if (ago < 86_400_000) return `${say}（${Math.floor(ago / 3_600_000)} 小时前）`;
  return `${say}（${Math.floor(ago / 86_400_000)} 天前）`;
}

export function footprintWhen(modified: number | undefined, now: number): string {
  if (!modified || !Number.isFinite(modified) || modified <= 0) return "";
  const then = new Date(modified);
  const diffMs = now - modified;
  if (diffMs < 60_000 && diffMs >= -60_000) return "刚刚";
  if (diffMs > 0 && diffMs < 3_600_000) return `${Math.floor(diffMs / 60_000)} 分钟前`;
  const clock = `${String(then.getHours()).padStart(2, "0")}:${String(then.getMinutes()).padStart(2, "0")}`;
  const today = new Date(now);
  const dayOf = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  if (dayOf(then) === dayOf(today)) return `今天 ${clock}`;
  const yesterday = new Date(now - 86_400_000);
  if (dayOf(then) === dayOf(yesterday)) return `昨天 ${clock}`;
  return `${then.getMonth() + 1}月${then.getDate()}日 ${clock}`;
}
