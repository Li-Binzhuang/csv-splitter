import { useState } from "react";
import { CHART_KINDS, parseChartLines, type ChartKind, type ChartSpec } from "../lib/charts";
import { CHART_THEMES } from "../lib/charttheme";

interface Props {
  columns: string[];
  initial: ChartSpec | null;
  onSave: (spec: Omit<ChartSpec, "id">) => void;
  onClose: () => void;
}

// Insert/edit one chart: region columns, aggregate, kind and the three titles.
// No expressions reach the user; the backend /chart computes the points.
export function ChartDialog({ columns, initial, onSave, onClose }: Props) {
  const [x, setX] = useState(initial?.x ?? columns[0] ?? "");
  const [y, setY] = useState(initial?.y ?? columns[1] ?? columns[0] ?? "");
  const [agg, setAgg] = useState(initial?.agg ?? "sum");
  const [kind, setKind] = useState<ChartKind>(initial?.kind ?? "bar");
  const [title, setTitle] = useState(initial?.title ?? "新建图表");
  const [xTitle, setXTitle] = useState(initial?.xTitle ?? "");
  const [yTitle, setYTitle] = useState(initial?.yTitle ?? "");
  const [theme, setTheme] = useState(initial?.theme ?? "default");
  const [lines, setLines] = useState((initial?.lines ?? []).join(", "));
  const [labels, setLabels] = useState(initial?.labels !== false);
  const [legend, setLegend] = useState(initial?.legend !== false);
  const [markers, setMarkers] = useState(initial?.markers !== false);

  return (
    <div className="chart-dialog-backdrop" onClick={onClose}>
      <section className="chart-dialog" role="dialog" aria-modal="true" aria-labelledby="chart-dialog-title" onClick={(event) => event.stopPropagation()}>
        <h2 id="chart-dialog-title">{initial ? "编辑图表" : "插入图表"}</h2>
        <label>
          图表标题
          <input value={title} onChange={(event) => setTitle(event.target.value)} />
        </label>
        <div className="chart-dialog-row">
          <label>
            分类列（X）
            <select value={x} onChange={(event) => setX(event.target.value)}>
              {columns.map((column) => (
                <option key={column} value={column}>
                  {column}
                </option>
              ))}
            </select>
          </label>
          <label>
            数值列（Y）
            <select value={y} onChange={(event) => setY(event.target.value)}>
              {columns.map((column) => (
                <option key={column} value={column}>
                  {column}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="chart-dialog-row">
          <label>
            聚合
            <select value={agg} onChange={(event) => setAgg(event.target.value)}>
              {["sum", "count", "mean", "min", "max"].map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label>
            图表类型
            <select value={kind} onChange={(event) => setKind(event.target.value as ChartKind)}>
              {CHART_KINDS.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          <label>
            配色
            <select value={theme} onChange={(event) => setTheme(event.target.value)}>
              {CHART_THEMES.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
        </div>
        <label className="check-row">
          <input type="checkbox" checked={labels} onChange={(event) => setLabels(event.target.checked)} />
          柱顶显示数值标签
        </label>
        <label className="check-row">
          <input type="checkbox" checked={legend} onChange={(event) => setLegend(event.target.checked)} />
          显示图例
        </label>
        <label className="check-row">
          <input type="checkbox" checked={markers} onChange={(event) => setMarkers(event.target.checked)} />
          折线显示数据点
        </label>
        <label>
          参考线（可选，逗号分隔的数值，最多 5 条）
          <input value={lines} placeholder="例如 5000, 10000" onChange={(event) => setLines(event.target.value)} />
        </label>
        <div className="chart-dialog-row">
          <label>
            X 轴标题
            <input value={xTitle} onChange={(event) => setXTitle(event.target.value)} />
          </label>
          <label>
            Y 轴标题
            <input value={yTitle} onChange={(event) => setYTitle(event.target.value)} />
          </label>
        </div>
        <div className="chart-dialog-actions">
          <button onClick={onClose}>取消</button>
          <button
            className="primary"
            disabled={!x || !y}
            onClick={() => onSave({ title, xTitle, yTitle, x, y, agg, kind, theme, lines: parseChartLines(lines), labels, legend, markers })}
          >
            {initial ? "保存图表" : "插入图表"}
          </button>
        </div>
      </section>
    </div>
  );
}
