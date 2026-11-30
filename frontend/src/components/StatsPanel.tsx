import { useState } from "react";
import { analyze, type StatsResponse } from "../lib/api";
import { emptyShare, formatNumber, formatShare, topValues } from "../lib/stats";
import { formatError } from "../lib/errors";
import { CollapsibleSection } from "./CollapsibleSection";

interface Props {
  path: string;
}

// Column profiles come from `/analyze`; the cards only format the returned numbers.
export function StatsPanel({ path }: Props) {
  const [data, setData] = useState<StatsResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const load = async () => {
    setBusy(true);
    setError("");
    try {
      setData(await analyze(path, 200));
    } catch (problem) {
      setData(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <CollapsibleSection id="stats" title="column profiles" className="stats-panel">
      <div className="report-controls">
        <button onClick={() => void load()} disabled={busy}>
          profile
        </button>
        {data ? <span className="matched">{data.columns.length} column(s)</span> : null}
      </div>
      {error ? <div className="error">{error}</div> : null}
      {data ? (
        <div className="cards">
          {data.columns.map((column) => (
            <article className="card" key={column.name}>
              <h3>{column.name}</h3>
              <p>
                empty {formatShare(emptyShare(column))} · distinct{" "}
                {column.distinct.toLocaleString()}
                {column.distinctTruncated ? " (capped)" : ""}
              </p>
              {column.numeric ? (
                <p>
                  min {formatNumber(column.numeric.min)} · mean{" "}
                  {formatNumber(column.numeric.mean)} · max{" "}
                  {formatNumber(column.numeric.max)}
                </p>
              ) : (
                <p className="hint">no numeric shape</p>
              )}
              {column.top.length > 0 ? (
                <p className="hint">
                  top: {topValues(column).map(([value, count]) => `${value}×${count}`).join(" · ")}
                </p>
              ) : null}
            </article>
          ))}
        </div>
      ) : (
        <p className="hint">profile samples up to 50k rows on the backend.</p>
      )}
    </CollapsibleSection>
  );
}
