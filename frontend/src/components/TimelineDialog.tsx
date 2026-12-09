import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { groupBy, schema, sheet as sheetMeta, type PivotResponse } from "../lib/api";
import { dateColumns } from "../lib/daterange";
import { timelinePoints, timelineSpan, timelineTotal, timelineWidth, type TimelinePoint } from "../lib/timeline";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  onClose: () => void;
}

// A date column grouped by day via /groupby; each group is a timeline marker.
// Sorting and sizing are presentation only; the counts come from the backend.
export function TimelineDialog({ path, onClose }: Props) {
  const [columns, setColumns] = useState<{ name: string; kind: string }[]>([]);
  const [rows, setRows] = useState(0);
  const [column, setColumn] = useState("");
  const [points, setPoints] = useState<TimelinePoint[]>([]);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    Promise.all([schema(path), sheetMeta(path)])
      .then(([sheet, meta]) => {
        if (!alive) return;
        const typed = sheet.columns.map((entry) => ({ name: entry.name, kind: entry.kind ?? "text" }));
        setColumns(typed);
        setRows(meta.rows);
        const dates = dateColumns(typed);
        setColumn((current) => current || dates[0] || typed[0]?.name || "");
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  const run = async () => {
    if (!column) return;
    setBusy(true);
    setError("");
    try {
      const countColumn = columns.find((entry) => entry.name !== column)?.name ?? column;
      const response: PivotResponse = await groupBy({
        path,
        by: column,
        agg: `${countColumn}:count`,
      });
      const next = timelinePoints(response.rows);
      setPoints(next);
      setStatus(`${timelineSpan(next)} · 事件 ${timelineTotal(next).toLocaleString()} 行`);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const max = Math.max(1, ...points.map((point) => point.count));

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog timeline-dialog" role="dialog" aria-modal="true" aria-labelledby="timeline-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="timeline-dialog-title">时间线</h2>
        <div className="dialog-grid">
          <label>
            日期列
            <select value={column} onChange={(event) => setColumn(event.target.value)}>
              {columns.map((entry) => (
                <option key={entry.name} value={entry.name}>
                  {entry.name} ({entry.kind})
                </option>
              ))}
            </select>
          </label>
          <button onClick={() => void run()} disabled={busy || !column}>
            {busy ? "汇总中…" : "生成时间线"}
          </button>
        </div>
        <p className="hint">按日期分组计数，括号里是每组的行数；表共 {rows.toLocaleString()} 行。</p>
        {points.length > 0 ? (
          <>
            <div className="timeline-strip">
              {points.map((point) => (
                <span className="timeline-mark" key={point.date}>
                  <span
                    className="timeline-dot"
                    style={{ width: `${timelineWidth(point.count, max)}px`, height: `${timelineWidth(point.count, max)}px` }}
                    title={`${point.date} · ${point.count} 行`}
                  />
                  <span className="timeline-date">{point.date.slice(5)}</span>
                </span>
              ))}
            </div>
            <p className="hint">
              事件合计 {timelineTotal(points).toLocaleString()} / 表 {rows.toLocaleString()} 行
            </p>
          </>
        ) : null}
        {status ? <p className="hint">{status}</p> : null}
        {error ? <div className="error">{error}</div> : null}
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
