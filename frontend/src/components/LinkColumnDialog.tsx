import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { rows as fetchRows, type RowsResponse } from "../lib/api";
import { linkColumns, linkSummary, linksInColumn } from "../lib/linkcol";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  columns: string[];
  onClose: () => void;
}

// Read a sample window, find URL cells, then let the user open or copy them.
// Detection is local text matching; the backend only serves the rows.
export function LinkColumnDialog({ path, columns, onClose }: Props) {
  const [sample, setSample] = useState<RowsResponse | null>(null);
  const [column, setColumn] = useState("");
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    setBusy(true);
    fetchRows({ path, start: 0, count: 2000 })
      .then((response) => {
        if (!alive) return;
        setSample(response);
        const discovered = linkColumns(response.rows, response.columns);
        setColumn((current) => current || discovered[0] || response.columns[0] || "");
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      })
      .finally(() => {
        if (alive) setBusy(false);
      });
    return () => {
      alive = false;
    };
  }, [path]);

  const entries = sample ? linksInColumn(sample.rows, sample.columns, column) : [];
  const discovered = sample ? linkColumns(sample.rows, sample.columns) : [];

  const openAll = () => {
    let opened = 0;
    for (const entry of entries) {
      window.open(entry.url, "_blank", "noopener,noreferrer");
      opened += 1;
    }
    setStatus(`已请求打开 ${opened} 个链接（若被浏览器拦截请允许弹窗）`);
  };

  const copyAll = async () => {
    try {
      await navigator.clipboard?.writeText(entries.map((entry) => entry.url).join("\n"));
      setStatus(`已复制 ${entries.length} 个链接`);
    } catch (problem) {
      setError(formatError(problem));
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog link-dialog" role="dialog" aria-modal="true" aria-labelledby="link-column-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="link-column-dialog-title">链接列</h2>
        {busy ? <p className="hint">读取样本窗口…</p> : null}
        {sample ? (
          <p className="hint">
            扫描前 {sample.rows.length.toLocaleString()} 行；发现 {discovered.length} 个含 URL 的列
            {discovered.length > 0 ? `（${discovered.join("、")}）` : ""}
          </p>
        ) : null}
        <label>
          列
          <select value={column} onChange={(event) => setColumn(event.target.value)}>
            {columns.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <p className="hint">{linkSummary(entries.length, sample?.rows.length ?? 0)}</p>
        <div className="links-list">
          {entries.length === 0 ? (
            <p className="hint">这一列的样本里没有 http(s) 链接。</p>
          ) : (
            entries.slice(0, 100).map((entry) => (
              <div className="link-item" key={`${entry.row}-${entry.url}`}>
                <span className="hint">第 {entry.row + 1} 行</span>
                <a href={entry.url} target="_blank" rel="noopener noreferrer">
                  {entry.url}
                </a>
              </div>
            ))
          )}
          {entries.length > 100 ? <p className="hint">仅列前 100 个；仍可全部复制/打开。</p> : null}
        </div>
        {status ? <p className="hint">{status}</p> : null}
        {error ? <div className="error">{error}</div> : null}
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
          <button disabled={entries.length === 0} onClick={() => void copyAll()}>
            复制全部链接
          </button>
          <button className="primary" disabled={entries.length === 0} onClick={openAll}>
            打开全部（{entries.length}）
          </button>
        </div>
      </section>
    </div>
  );
}
