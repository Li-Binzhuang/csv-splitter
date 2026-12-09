import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { analyze, querySql, type StatsResponse } from "../lib/api";
import { boundsLabel, iqrBounds, outlierCountSql, quartileSql, type OutlierBounds } from "../lib/outliers";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  onMark: (column: string, bounds: OutlierBounds) => void;
  onClose: () => void;
}

// Quartiles are one backend SQL query; the count is another. The browser only
// turns q1/q3 into bounds and paints matching cells.
export function OutlierDialog({ path, onMark, onClose }: Props) {
  const [profile, setProfile] = useState<StatsResponse | null>(null);
  const [column, setColumn] = useState("");
  const [bounds, setBounds] = useState<OutlierBounds | null>(null);
  const [count, setCount] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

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

  const run = async () => {
    setBusy(true);
    setError("");
    try {
      const quartiles = await querySql(path, quartileSql(column));
      const q1 = Number(quartiles.rows[0]?.[0]);
      const q3 = Number(quartiles.rows[0]?.[1]);
      const next = iqrBounds(q1, q3);
      if (!next) throw new Error("该列无法计算四分位距");
      setBounds(next);
      const counted = await querySql(path, outlierCountSql(column, next));
      setCount(Number(counted.rows[0]?.[0] ?? 0));
    } catch (problem) {
      setBounds(null);
      setCount(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog outlier-dialog" role="dialog" aria-modal="true" aria-labelledby="outlier-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="outlier-dialog-title">异常值标记</h2>
        {numericColumns.length === 0 && profile ? <p className="hint">没有识别出数值列。</p> : null}
        {numericColumns.length > 0 ? (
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
            <button onClick={() => void run()} disabled={busy || !column}>
              {busy ? "计算中…" : "计算 IQR"}
            </button>
          </div>
        ) : null}
        {bounds ? <p className="hint">{boundsLabel(bounds)}</p> : null}
        {count !== null ? <p className="hint">阈值外 {count.toLocaleString()} 行（后端 COUNT 查询）</p> : null}
        {error ? <div className="error">{error}</div> : null}
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button
            className="primary"
            disabled={!bounds || !column}
            onClick={() => bounds && onMark(column, bounds)}
          >
            标记到网格
          </button>
        </div>
      </section>
    </div>
  );
}
