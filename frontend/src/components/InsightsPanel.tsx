import { useEffect, useState } from "react";
import {
  capabilities,
  chartData,
  schema,
  type CapabilitiesResponse,
  type ChartDataResponse,
} from "../lib/api";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
}

const AGGS = ["sum", "count", "mean", "min", "max"] as const;

// Charts only. Grouping/aggregation is the PivotDialog's job; this panel picks a
// category column, a measure column and an aggregate from dropdowns and draws the
// points `/chart` returns.
export function InsightsPanel({ path }: Props) {
  const [tab, setTab] = useState<"chart" | "capabilities">("chart");
  const [columns, setColumns] = useState<string[]>([]);
  const [chartX, setChartX] = useState("");
  const [chartMeasure, setChartMeasure] = useState("");
  const [chartAgg, setChartAgg] = useState<(typeof AGGS)[number]>("sum");
  const [chartType, setChartType] = useState("line");
  const [chart, setChart] = useState<ChartDataResponse | null>(null);
  const [caps, setCaps] = useState<CapabilitiesResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    schema(path)
      .then((sheet) => {
        if (!alive) return;
        const names = sheet.columns.map((column) => column.name);
        setColumns(names);
        setChartX((current) => current || names[0] || "");
        setChartMeasure((current) => current || names[0] || "");
      })
      .catch((problem) => setError(formatError(problem)));
    return () => {
      alive = false;
    };
  }, [path]);

  const runChart = async () => {
    if (!chartX || !chartMeasure) return;
    setBusy(true);
    setError("");
    try {
      setChart(
        await chartData({ path, x: chartX, y: `${chartMeasure}:${chartAgg}`, type: chartType }),
      );
    } catch (problem) {
      setChart(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const maxPoint = chart
    ? Math.max(1, ...chart.series.flatMap((series) => series.points.map((p) => p ?? 0)))
    : 1;

  const loadCaps = async () => {
    setBusy(true);
    setError("");
    try {
      setCaps(await capabilities());
    } catch (problem) {
      setCaps(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="insights-panel">
      <h2>insights</h2>
      <div className="tabs">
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

      {tab === "chart" ? (
        <>
          <div className="dialog-grid">
            <label>
              category column
              <select value={chartX} onChange={(event) => setChartX(event.target.value)}>
                {columns.map((column) => (
                  <option key={column} value={column}>
                    {column}
                  </option>
                ))}
              </select>
            </label>
            <label>
              measure column
              <select value={chartMeasure} onChange={(event) => setChartMeasure(event.target.value)}>
                {columns.map((column) => (
                  <option key={column} value={column}>
                    {column}
                  </option>
                ))}
              </select>
            </label>
            <label>
              aggregate
              <select
                value={chartAgg}
                onChange={(event) => setChartAgg(event.target.value as (typeof AGGS)[number])}
              >
                {AGGS.map((agg) => (
                  <option key={agg} value={agg}>
                    {agg}
                  </option>
                ))}
              </select>
            </label>
            <label>
              type
              <select value={chartType} onChange={(event) => setChartType(event.target.value)}>
                <option value="line">line</option>
                <option value="bar">bar</option>
              </select>
            </label>
          </div>
          <div className="report-controls">
            <button onClick={() => void runChart()} disabled={busy || !chartX || !chartMeasure}>
              draw chart
            </button>
            <span className="hint">
              grouping and aggregation live in 数据 → 分组汇总 (the pivot dialog)
            </span>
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
                {chart.rows} row(s) aggregated by /chart; {chart.type} points rendered here.
              </p>
            </div>
          ) : (
            <p className="hint">pick columns and draw; the backend computes the points.</p>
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
            <dl className="caps">
              <dt>version</dt>
              <dd>{caps.version}</dd>
              <dt>duckdb</dt>
              <dd>{caps.duckdb ? "available" : "absent"}</dd>
              <dt>strict params</dt>
              <dd>{caps.strictParams ? "yes" : "no"}</dd>
              <dt>engines</dt>
              <dd>{caps.engines.join(", ") || "—"}</dd>
              <dt>reads</dt>
              <dd>{caps.reads.join(", ") || "—"}</dd>
              <dt>writes</dt>
              <dd>{caps.writes.join(", ") || "—"}</dd>
              <dt>edit actions</dt>
              <dd>{caps.editActions.join(", ") || "—"}</dd>
              <dt>limits</dt>
              <dd>{JSON.stringify(caps.limits)}</dd>
            </dl>
          ) : (
            <p className="hint">capabilities come from /capabilities.</p>
          )}
        </>
      ) : null}
    </section>
  );
}
