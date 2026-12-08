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

/** The wire names stay; the menu reads like the rest of the interface. */
const AGG_LABELS: Record<(typeof AGGS)[number], string> = {
  sum: "求和",
  count: "计数",
  mean: "平均",
  min: "最小",
  max: "最大",
};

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
      <h2>洞察</h2>
      <div className="tabs">
        <button className={tab === "chart" ? "tab active" : "tab"} onClick={() => setTab("chart")}>
          图表
        </button>
        <button
          className={tab === "capabilities" ? "tab active" : "tab"}
          onClick={() => {
            setTab("capabilities");
            if (!caps) void loadCaps();
          }}
        >
          能力
        </button>
      </div>

      {error ? <div className="error">{error}</div> : null}

      {tab === "chart" ? (
        <>
          <div className="dialog-grid">
            <label>
              分类列
              <select value={chartX} onChange={(event) => setChartX(event.target.value)}>
                {columns.map((column) => (
                  <option key={column} value={column}>
                    {column}
                  </option>
                ))}
              </select>
            </label>
            <label>
              数值列
              <select value={chartMeasure} onChange={(event) => setChartMeasure(event.target.value)}>
                {columns.map((column) => (
                  <option key={column} value={column}>
                    {column}
                  </option>
                ))}
              </select>
            </label>
            <label>
              聚合
              <select
                value={chartAgg}
                onChange={(event) => setChartAgg(event.target.value as (typeof AGGS)[number])}
              >
                {AGGS.map((agg) => (
                  <option key={agg} value={agg}>
                    {AGG_LABELS[agg]}
                  </option>
                ))}
              </select>
            </label>
            <label>
              图表类型
              <select value={chartType} onChange={(event) => setChartType(event.target.value)}>
                <option value="line">折线</option>
                <option value="bar">柱状</option>
              </select>
            </label>
          </div>
          <div className="report-controls">
            <button onClick={() => void runChart()} disabled={busy || !chartX || !chartMeasure}>
              画图
            </button>
            <span className="hint">
              分组与聚合请用「数据 → 透视表…」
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
                基于 {chart.rows.toLocaleString()} 行汇总，下面是 {chart.type} 图的数据点。
              </p>
            </div>
          ) : (
            <p className="hint">选好列再画图；数据点由后端计算。</p>
          )}
        </>
      ) : null}

      {tab === "capabilities" ? (
        <>
          <div className="report-controls">
            <button onClick={() => void loadCaps()} disabled={busy}>
              重新加载
            </button>
          </div>
          {caps ? (
            <dl className="caps">
              <dt>版本</dt>
              <dd>{caps.version}</dd>
              <dt>SQL 引擎</dt>
              <dd>{caps.duckdb ? "可用" : "未启用"}</dd>
              <dt>严格参数</dt>
              <dd>{caps.strictParams ? "是" : "否"}</dd>
              <dt>可用的引擎</dt>
              <dd>{caps.engines.join(", ") || "—"}</dd>
              <dt>只读接口</dt>
              <dd>{caps.reads.join(", ") || "—"}</dd>
              <dt>写入接口</dt>
              <dd>{caps.writes.join(", ") || "—"}</dd>
              <dt>编辑操作</dt>
              <dd>{caps.editActions.join(", ") || "—"}</dd>
              <dt>各接口上限</dt>
              <dd>{JSON.stringify(caps.limits)}</dd>
            </dl>
          ) : (
            <p className="hint">能力清单来自后端的能力接口。</p>
          )}
        </>
      ) : null}
    </section>
  );
}
