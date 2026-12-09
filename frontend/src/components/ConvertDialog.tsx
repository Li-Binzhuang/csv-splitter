import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { exportUrl, sheet as sheetMeta } from "../lib/api";
import { formatError } from "../lib/errors";
import { convertRefusal } from "../lib/convert";
import { formatBytes } from "../lib/zipdownload";
import {
  CONVERT_FORMATS,
  convertName,
  materialisesRows,
  formatInfo,
  rowLimit,
  type ConvertFormat,
} from "../lib/convert";

/** Rows a materialised (non-CSV) export can carry; see `crates/core/src/sql.rs`. */
const MATERIALISED_ROW_CAP = 100_000;

interface Props {
  path: string;
  where?: string;
  onClose: () => void;
}

// One form for all four output formats: pick a format, optionally keep the current
// filter, pick a row limit. The download is the backend's `/export` output.
export function ConvertDialog({ path, where, onClose }: Props) {
  const [format, setFormat] = useState<ConvertFormat>("xlsx");
  const [limit, setLimit] = useState("");
  const [filtered, setFiltered] = useState(Boolean(where));
  const info = formatInfo(format);
  const rows = rowLimit(limit);
  // Without a limit the endpoint falls back to its own default (1,000 rows) while this dialog
  // said "全部行" — a conversion that quietly kept a thousand rows and dropped the rest. Ask
  // the sheet how tall it is and ask for that many (the backend caps a volume at 500,000).
  const [total, setTotal] = useState(0);
  useEffect(() => {
    let alive = true;
    void sheetMeta(path)
      .then((meta) => {
        if (alive) setTotal(meta.rows);
      })
      .catch(() => setTotal(0));
    return () => {
      alive = false;
    };
  }, [path]);
  // Only the materialising formats have a ceiling: CSV is a byte copy and streams every row,
  // so capping it would bring back a truncation the reader never had.
  const wanted = rows || (total > 0 && materialisesRows(format) ? total : 0);
  const capped = materialisesRows(format) && wanted > MATERIALISED_ROW_CAP ? MATERIALISED_ROW_CAP : wanted;
  const truncated = total > capped && capped > 0;
  // A 5,000,000-row conversion takes seconds; a plain link gave the reader nothing to look at
  // until the browser's own download bar appeared. Fetch it here instead, so the dialog can
  // show the bytes arriving and then say where the file went.
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState("");
  const [done, setDone] = useState("");
  const [problem, setProblem] = useState("");
  const href = exportUrl(path, {
    format,
    limit: capped || undefined,
    where: filtered && where ? where : undefined,
  });
  const name = convertName(path, format);

  const run = async () => {
    setBusy(true);
    setProblem("");
    setDone("");
    setProgress("正在生成…");
    try {
      const response = await fetch(href);
      if (!response.ok) {
        // Same rule as the export, report and pack paths: read the sentence out of the body
        // rather than pasting the JSON after "HTTP 400".
        setProgress("");
        setProblem(convertRefusal(response.status, await response.text()));
        return;
      }
      const total = Number(response.headers.get("content-length") ?? 0);
      const chunks: BlobPart[] = [];
      let received = 0;
      const reader = response.body?.getReader();
      if (reader) {
        for (;;) {
          const { done: finished, value } = await reader.read();
          if (finished) break;
          if (!value) continue;
          chunks.push(value as BlobPart);
          received += value.byteLength;
          setProgress(
            total > 0
              ? `正在生成…${Math.min(100, Math.round((received / total) * 100))}%（${formatBytes(received)} / ${formatBytes(total)}）`
              : `正在生成…已收到 ${formatBytes(received)}`,
          );
        }
      }
      const blob = new Blob(chunks);
      const objectUrl = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      anchor.href = objectUrl;
      anchor.download = name;
      document.body.appendChild(anchor);
      anchor.click();
      document.body.removeChild(anchor);
      window.setTimeout(() => URL.revokeObjectURL(objectUrl), 10_000);
      setProgress("");
      setDone(`已生成 ${formatBytes(blob.size)}，正在下载 ${name}`);
    } catch (error) {
      setProgress("");
      setProblem(formatError(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="convert-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="convert-dialog-title">格式转换</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <div className="dialog-grid">
          <label>
            目标格式
            <select value={format} onChange={(event) => setFormat(event.target.value as ConvertFormat)}>
              {CONVERT_FORMATS.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            行数上限（留空＝全部行）
            <input value={limit} onChange={(event) => setLimit(event.target.value)} size={8} />
          </label>
          {where ? (
            <label className="check-row">
              <input
                type="checkbox"
                checked={filtered}
                onChange={(event) => setFiltered(event.target.checked)}
              />
              保留当前筛选
            </label>
          ) : null}
        </div>

        <p className="hint">{info?.hint ?? ""}</p>
        <p className="hint">
          {name}
          {rows
            ? ` · 前 ${rows.toLocaleString()} 行`
            : truncated
              ? ` · 前 ${capped.toLocaleString()} 行（共 ${total.toLocaleString()} 行；一次最多转换 ${capped.toLocaleString()} 行（后端上限），其余请用「分卷导出」）`
              : " · 全部行"}
          {filtered && where ? ` · filter ${where}` : ""}
        </p>
        <p className="hint">由后端写出文件；原文件不会被改动。</p>

        {progress ? <p className="hint convert-progress">{progress}</p> : null}
        {done ? <p className="hint convert-done">{done}</p> : null}
        {problem ? <p className="error">{problem}</p> : null}

        <footer className="dialog-actions">
          <button className="primary" onClick={() => void run()} disabled={busy}>
            {busy ? "正在生成…" : `生成并下载 ${name}`}
          </button>
        </footer>
      </section>
    </div>
  );
}
