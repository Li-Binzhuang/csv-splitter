import { useState } from "react";
import {
  ApiError,
  capabilities,
  chartData,
  pivot,
  type CapabilitiesResponse,
  type ChartDataResponse,
  type PivotResponse,
} from "../lib/api";

interface Props {
  path: string;
}

// Read-only panels over /pivot, /chart and /capabilities. The numbers are the
// backend's aggregate engine; this file only draws them.
export function InsightsPanel({ path }: Props) {
  const [tab, setTab] = useState<"pivot" | "chart" | "capabilities">("pivot");
  const [pivotRows, setPivotRows] = useState("");
  const [pivotValues, setPivotValues] = useState("");
  const [pivotResult, setPivotResult] = useState<PivotResponse | null>(null);
  const [chartX, setChartX] = useState("");
  const [chartY, setChartY] = useState("");
  const [chartType, setChartType] = useState("line");
  const [chart, setChart] = useState<ChartDataResponse | null>(null);
  const [caps, setCaps] = useState<CapabilitiesResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const runPivot = async () => {
    setBusy(true);
    setError("");
    try {
      setPivotResult(await pivot({ path, rows: pivotRows, values: pivotValues }));
    } catch (problem) {
      setPivotResult(null);
      setError(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  const runChart = async () => {
    setBusy(true);
    setError("");
    try {
      setChart(await chartData({ path, x: chartX, y: chartY, type: chartType }));
    } catch (problem) {
      setChart(null);
      setError(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  const loadCaps = async () => {
    setBusy(true);
    setError("");
    try {
      setCaps(await capabilities());
    } catch (problem) {
      setCaps(null);
      setError(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  const maxPoint = chart
    ? Math.max(1, ...chart.series.flatMap((series) => series.points.map((p) => p ?? 0)))
    : 1;

  return (
    <section className="insights-panel">
      <h2>insights</h2>
      <div className="tabs">
        <button className={tab === "pivot" ? "tab active" : "tab"} onClick={() => setTab("pivot")}>
          pivot
        </button>
        <button className={tab === "chart" ? "tab active" : "tab"} onClick={() => setTab("chart")}>
          chart
        </button>
        <button
          className={tab === "capabilities" ? "tab active" : "tab"}
          onClick={() => {
            setTab("capabilities");
            if (!caps) void loadCaps();
          }}
        >
          capabilities
        </button>
      </div>

      {error ? <div className="error">{error}</div> : null}

      {tab === "pivot" ? (
        <>
          <div className="report-controls">
            <label>
              rows
              <input
                value={pivotRows}
                placeholder="city"
                onChange={(event) => setPivotRows(event.target.value)}
                size={16}
              />
            </label>
            <label>
              values
              <input
                value={pivotValues}
                placeholder="amount:sum,amount:count"
                onChange={(event) => setPivotValues(event.target.value)}
                size={26}
              />
            </label>
            <button onClick={() => void runPivot()} disabled={busy || !pivotRows || !pivotValues}>
              pivot
            </button>
          </div>
          {pivotResult ? (
            <table className="mini-grid">
              <thead>
                <tr>
                  {pivotResult.columns.map((column) => (
                    <th key={column}>{column}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {pivotResult.rows.map((row, index) => (
                  <tr key={index}>
                    {row.map((cell, cellIndex) => (
                      <td key={cellIndex}>{cell}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <p className="hint">pivot sums come from the backend aggregate engine.</p>
          )}
        </>
      ) : null}

      {tab === "chart" ? (
        <>
          <div className="report-controls">
            <label>
              x
              <input
                value={chartX}
                placeholder="city"
                onChange={(event) => setChartX(event.target.value)}
                size={14}
              />
            </label>
            <label>
              y
              <input
                value={chartY}
                placeholder="amount:sum"
                onChange={(event) => setChartY(event.target.value)}
                size={16}
              />
            </label>
            <label>
              type
              <select value={chartType} onChange={(event) => setChartType(event.target.value)}>
                <option value="line">line</option>
                <option value="bar">bar</option>
              </select>
            </label>
            <button onClick={() => void runChart()} disabled={busy || !chartX || !chartY}>
              chart
            </button>
          </div>
          {chart ? (
            <div className="chart-box">
              {chart.series.map((series) => (
                <div key={series.name} className="chart-series">
                  <span className="chart-name">{series.name}</span>
                  <div className="bars">
                    {series.points.map((point, index) => (
                      <span
                        key={index}
                        className="bar"
                        title={`${chart.categories[index]}: ${point ?? "null"}`}
                        style={{ height: `${Math.round(((point ?? 0) / maxPoint) * 100)}%` }}
                      />
                    ))}
                  </div>
                </div>
              ))}
              <div className="chart-labels">
                {chart.categories.map((category) => (
                  <span key={category}>{category}</span>
                ))}
              </div>
              <p className="hint">
                {chart.rows} row(s) aggregated by the backend; {chart.type} points rendered here.
              </p>
            </div>
          ) : (
            <p className="hint">chart categories/points are computed by the backend.</p>
          )}
        </>
      ) : null}

      {tab === "capabilities" ? (
        <>
          <div className="report-controls">
            <button onClick={() => void loadCaps()} disabled={busy}>
              reload
            </button>
          </div>
          {caps ? (
            <div className="caps">
              <p>
                csvx {caps.version} · engines {caps.engines.join(", ")} · duckdb{" "}
                {caps.duckdb ? "on" : "off"} · strict params {caps.strictParams ? "on" : "off"}
              </p>
              <p>
                reads {caps.reads.length} · writes {caps.writes.length} · edit actions{" "}
                {caps.editActions.length} · apply-edit routes {caps.applyEdits.length}
              </p>
              <pre>{JSON.stringify(caps.limits, null, 2)}</pre>
            </div>
          ) : (
            <p className="hint">loading /capabilities…</p>
          )}
        </>
      ) : null}
    </section>
  );
}
