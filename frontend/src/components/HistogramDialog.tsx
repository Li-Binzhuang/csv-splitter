import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { analyze, querySql, type StatsResponse } from "../lib/api";
import { binEdges, histogramLabel, histogramSql, sumCounts } from "../lib/histogram";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  onClose: () => void;
}

// Pick a numeric column, ask the backend for one SQL GROUP BY over bins, and
// draw the counts. No row values are aggregated in the browser.
export function HistogramDialog({ path, onClose }: Props) {
  const [profile, setProfile] = useState<StatsResponse | null>(null);
  const [column, setColumn] = useState("");
  const [bins, setBins] = useState(10);
  const [rows, setRows] = useState<string[][]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [ran, setRan] = useState(false);

  useEffect(() => {
    let alive = true;
    analyze(path)
      .then((response) => {
        if (!alive) return;
        setProfile(response);
        const numeric = response.columns.find((entry) => entry.numeric);
        setColumn((current) => current || numeric?.name || "");
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  const numericColumns = profile ? profile.columns.filter((entry) => entry.numeric) : [];
  const selected = numericColumns.find((entry) => entry.name === column);
  const edges = selected?.numeric ? binEdges(selected.numeric.min, selected.numeric.max, bins) : [];
  const maxCount = Math.max(1, ...rows.map((row) => Number(row[1]) || 0));

  const run = async () => {
    if (!selected?.numeric) return;
    setBusy(true);
    setError("");
    try {
      const sql = histogramSql(column, selected.numeric.min, selected.numeric.max, bins);
      const result = await querySql(path, sql);
      setRows(result.rows);
      setRan(true);
    } catch (problem) {
      setRows([]);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog histogram-dialog" role="dialog" aria-modal="true" aria-labelledby="histogram-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="histogram-dialog-title">数值分布</h2>
        {numericColumns.length === 0 && profile ? (
          <p className="hint">没有识别出数值列。</p>
        ) : (
          <>
            <div className="dialog-grid">
              <label>
                数值列
                <select value={column} onChange={(event) => setColumn(event.target.value)}>
                  {numericColumns.map((entry) => (
                    <option key={entry.name} value={entry.name}>
                      {entry.name}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                桶数
                <input
                  type="number"
                  min={2}
                  max={50}
                  value={bins}
                  onChange={(event) => setBins(Number(event.target.value))}
                />
              </label>
              <button onClick={() => void run()} disabled={busy || !selected}>
                {busy ? "计算中…" : "计算分布"}
              </button>
            </div>
            {selected?.numeric ? (
              <p className="hint">
                {histogramLabel(selected.numeric.min, selected.numeric.max, bins)} · 非空数值{" "}
                {selected.numeric.count.toLocaleString()} 行
              </p>
            ) : null}
            {ran ? (
              <div className="histogram-bars">
                {rows.map((row) => {
                  const index = Number(row[0]);
                  const count = Number(row[1]) || 0;
                  const edge = edges[index];
                  return (
                    <div className="histogram-row" key={row[0]}>
                      <span className="histogram-label">
                        {edge ? `${edge.from.toFixed(1)} – ${edge.to.toFixed(1)}` : row[0]}
                      </span>
                      <span className="histogram-track">
                        <span className="histogram-fill" style={{ width: `${(count / maxCount) * 100}%` }} />
                      </span>
                      <span className="histogram-count">{count.toLocaleString()}</span>
                    </div>
                  );
                })}
                <p className="hint">
                  桶计数合计 {sumCounts(rows).toLocaleString()}；应等于非空数值行数{" "}
                  {selected?.numeric?.count.toLocaleString() ?? "?"}
                </p>
              </div>
            ) : null}
          </>
        )}
        {error ? <div className="error">{error}</div> : null}
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
