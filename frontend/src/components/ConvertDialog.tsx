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
        <header className="section-head">
          <h2>convert</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>

        <div className="dialog-grid">
          <label>
            target format
            <select value={format} onChange={(event) => setFormat(event.target.value as ConvertFormat)}>
              {CONVERT_FORMATS.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            row limit (blank = all rows)
            <input value={limit} onChange={(event) => setLimit(event.target.value)} size={8} />
          </label>
          {where ? (
            <label className="check-row">
              <input
                type="checkbox"
                checked={filtered}
                onChange={(event) => setFiltered(event.target.checked)}
              />
              keep the current filter
            </label>
          ) : null}
        </div>

        <p className="hint">{info?.hint ?? ""}</p>
        <p className="hint">
          {name}
          {rows ? ` · first ${rows.toLocaleString()} row(s)` : " · all rows"}
          {filtered && where ? ` · filter ${where}` : ""}
        </p>
        <p className="hint">the backend writes the bytes; the original file is never changed.</p>

        <footer className="dialog-actions">
          <a className="button-link" href={href} download={name} onClick={() => setTimeout(onClose, 0)}>
            download {name}
          </a>
        </footer>
      </section>
    </div>
  );
}
