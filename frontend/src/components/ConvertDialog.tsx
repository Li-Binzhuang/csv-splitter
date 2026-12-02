import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { exportUrl } from "../lib/api";
import {
  CONVERT_FORMATS,
  convertName,
  formatInfo,
  rowLimit,
  type ConvertFormat,
} from "../lib/convert";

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
  const href = exportUrl(path, {
    format,
    limit: rows,
    where: filtered && where ? where : undefined,
  });
  const name = convertName(path, format);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2>转换格式</h2>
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
          {rows ? ` · 前 ${rows.toLocaleString()} 行` : " · 全部行"}
          {filtered && where ? ` · filter ${where}` : ""}
        </p>
        <p className="hint">由后端写出文件；原文件不会被改动。</p>

        <footer className="dialog-actions">
          <a className="button-link" href={href} download={name} onClick={() => setTimeout(onClose, 0)}>
            下载 {name}
          </a>
        </footer>
      </section>
    </div>
  );
}
