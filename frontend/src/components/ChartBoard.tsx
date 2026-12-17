import {
  deleteConfirmText,
  RemovedChart,
  removeChartAt,
  restoreChart,
  undoneDeleteText,
} from "../lib/chartdelete";
import {
  CHART_DEFAULT,
  ChartPaneState,
  chartPaneLabel,
  loadChartPane,
  resizeChartFromDrag,
  saveChartPane,
  toggleChartPane,
} from "../lib/chartpane";
import { useEffect, useState } from "react";
import { chartData, schema, type ChartDataResponse } from "../lib/api";
import {
  nextChartId,
  parseCharts,
  serializeCharts,
  chartSummary,
  type ChartSpec,
} from "../lib/charts";
import { describeError, formatError } from "../lib/errors";
import { ChartDialog } from "./ChartDialog";
import { chartPngName, exportChartPng } from "../lib/chartexport";
import { exportByteNote } from "../lib/exportbytes";
import { themeColors, themeLabel } from "../lib/charttheme";
import {
  boardHead,
  clearClickNotice,
  clickLabel,
  historySummary,
  pushClick,
  undoClick,
  undoClickNotice,
  type ChartClick,
} from "../lib/chartnav";
import { lineY } from "../lib/charts";
import { chartKindLabel } from "../lib/charts";
import { CHART_GRID_KEY, gridLabel, gridTicks, parseGrid, serializeGrid } from "../lib/chartgrid";
import {
  loadTable,
  saveTable,
  shareLabel,
  tableLabel,
  tableRows,
  valueLabel,
} from "../lib/charttable";
import { formatLabel } from "../lib/chartlabels";
import { tooltipText } from "../lib/charttooltip";
import { legendGroups } from "../lib/chartgroups";
import { refBadgeLabel, refLineSummary } from "../lib/chartrefs";
import { markerRadius } from "../lib/chartmarkers";

interface Props {
  path: string;
  onDrill?: (column: string, value: string) => void;
  onHighlight?: (column: string, value: string) => void;
}

function storageKey(path: string): string {
  return `csvx.charts.v1:${path}`;
}

function loadGrid(): boolean {
  try {
    return parseGrid(localStorage.getItem(CHART_GRID_KEY));
  } catch {
    return true;
  }
}

function loadCharts(path: string): ChartSpec[] {
  try {
    return parseCharts(localStorage.getItem(storageKey(path)));
  } catch {
    return [];
  }
}

// Charts live above the grid: the points always come from /chart, so the
// browser never re-aggregates. Each card can be edited or deleted.
export function ChartBoard({ path, onDrill, onHighlight }: Props) {
  const [columns, setColumns] = useState<string[]>([]);
  const [charts, setCharts] = useState<ChartSpec[]>(() => loadCharts(path));
  // How much of the window the charts may take; remembered across sessions.
  const [pane, setPane] = useState<ChartPaneState>(() => loadChartPane());
  // Deleting a chart asks first; the notice afterwards can put it back.
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  const [lastRemoved, setLastRemoved] = useState<RemovedChart<ChartSpec> | null>(null);
  const updatePane = (change: (current: ChartPaneState) => ChartPaneState) => {
    setPane((current) => {
      const next = change(current);
      saveChartPane(next);
      return next;
    });
  };
  const [exporting, setExporting] = useState("");
  const [exportError, setExportError] = useState("");
  const [data, setData] = useState<Record<string, ChartDataResponse>>({});
  const [editing, setEditing] = useState<ChartSpec | null>(null);
  const [inserting, setInserting] = useState(false);
  const [error, setError] = useState("");
  const [history, setHistory] = useState<ChartClick[]>([]);
  const [note, setNote] = useState("");
  const [grid, setGrid] = useState<boolean>(() => loadGrid());
  const [dataTable, setDataTable] = useState<boolean>(() => loadTable());

  useEffect(() => {
    setCharts(loadCharts(path));
    setData({});
    setEditing(null);
    setInserting(false);
    let alive = true;
    schema(path)
      .then((sheet) => {
        if (alive) setColumns(sheet.columns.map((column) => column.name));
      })
      .catch((problem) => {
        if (!alive) return;
        // The sheet could not be read at all: the grid below already explains that, and a
        // second copy in the chart row only makes the screen look broken twice.
        const failure = describeError(problem);
        setError(/没有表头行/.test(failure.message) ? "" : formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  useEffect(() => {
    const onWorkspace = (event: Event) => {
      const detail = (event as CustomEvent<{ path?: string }>).detail;
      if (!detail || detail.path === path) setCharts(loadCharts(path));
    };
    window.addEventListener("csvx-charts-changed", onWorkspace);
    return () => window.removeEventListener("csvx-charts-changed", onWorkspace);
  }, [path]);

  useEffect(() => {
    let alive = true;
    Promise.all(
      charts.map(async (chart) => {
        try {
          const response = await chartData({
            path,
            x: chart.x,
            y: `${chart.y}:${chart.agg}`,
            type: chart.kind,
          });
          return [chart.id, response] as const;
        } catch (problem) {
          return [chart.id, problem] as const;
        }
      }),
    ).then((results) => {
      if (!alive) return;
      const next: Record<string, ChartDataResponse> = {};
      for (const [id, value] of results) {
        if (value && typeof value === "object" && "series" in value) {
          next[id] = value as ChartDataResponse;
        }
      }
      setData(next);
    });
    return () => {
      alive = false;
    };
  }, [charts, path]);

  const save = (spec: Omit<ChartSpec, "id">) => {
    const next = editing
      ? charts.map((chart) => (chart.id === editing.id ? { ...spec, id: chart.id } : chart))
      : [...charts, { ...spec, id: nextChartId(charts) }];
    setCharts(next);
    try {
      localStorage.setItem(storageKey(path), serializeCharts(next));
    } catch {
      setError("图表已保存到本次会话，但浏览器存储不可用（刷新或重开页面后会丢）——请先导出图表留档");
    }
    setEditing(null);
    setInserting(false);
  };

  const toggleLegend = (chart: ChartSpec) => {
    const next = charts.map((entry) =>
      entry.id === chart.id ? { ...entry, legend: entry.legend === false } : entry,
    );
    setCharts(next);
    try {
      localStorage.setItem(storageKey(path), serializeCharts(next));
    } catch {
      // Preference stays in this session.
    }
  };

  const remove = (id: string) => {
    const { charts: next, removed } = removeChartAt(charts, id);
    setCharts(next);
    setLastRemoved(removed);
    setConfirmDelete(null);
    setNote(undoneDeleteText(removed));
    localStorage.setItem(storageKey(path), serializeCharts(next));
  };

  const undoRemove = () => {
    setCharts((current) => {
      const next = restoreChart(current, lastRemoved);
      localStorage.setItem(storageKey(path), serializeCharts(next));
      return next;
    });
    setLastRemoved(null);
    setNote("图表已放回原位");
  };

  const head = boardHead(charts.length, history.length, columns.length);
  return (
    <section
      className={pane.collapsed ? "chart-board collapsed" : "chart-board"}
      /* No charts means no fixed height: an empty strip must not eat the table's rows. */
      style={
        pane.collapsed || charts.length === 0 || inserting ? undefined : { height: pane.height }
      }
    >
      <div className="chart-board-head">
        <strong>图表</strong>
        {/* Two charts can squeeze the table to four rows; this gives the table its space
            back without throwing the charts away. */}
        <button className="link-button" onClick={() => updatePane((current) => toggleChartPane(current))}>
          {chartPaneLabel(pane.collapsed)}
        </button>
        {head.insert ? (
          <button className="button-link" onClick={() => setInserting(true)}>
            插入图表…
          </button>
        ) : null}
        <span className="hint">
          {charts.length === 0 ? "选分类列、数值列与类型即可，由后端聚合" : `${charts.length} 张图表`}
        </span>
        {/* No dead controls: a counter reading "点击历史 0" looks broken, and buttons that
            cannot be pressed only take space away from the data. */}
        {head.historyBadge ? <span className="hint">{historySummary(history)}</span> : null}
        {head.historyActions ? (
        <button
          className="button-link"
          onClick={() => {
            const next = undoClick(history);
            const last = history.at(-1);
            setHistory(next);
            setNote(undoClickNotice(last ?? null));
            const previous = next.at(-1);
            if (previous && !previous.drill) onHighlight?.(previous.column, previous.value);
            else if (last && !last.drill) onHighlight?.("", "");
          }}
        >
          撤销上一次
        </button>
        ) : null}
        {head.historyActions ? (
        <button
          className="button-link"
          onClick={() => {
            setNote(clearClickNotice(history.length));
            setHistory([]);
            onHighlight?.("", "");
          }}
        >
          清除历史
        </button>
        ) : null}
        {head.displayToggles ? (
        <>
        <button
          className="button-link"
          onClick={() => {
            const next = !grid;
            setGrid(next);
            try {
              localStorage.setItem(CHART_GRID_KEY, serializeGrid(next));
            } catch {
              // Preference stays for this session.
            }
          }}
        >
          {gridLabel(grid)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            const next = !dataTable;
            setDataTable(next);
            saveTable(next);
          }}
          title="在图形下方列出图表用的数据点"
        >
          {tableLabel(dataTable)}
        </button>
        </>
        ) : null}
        {error ? <span className="chart-board-error">{error}</span> : null}
        {note ? <span className="hint">{note}</span> : null}
        {lastRemoved ? (
          <button className="button-link" onClick={undoRemove}>
            撤销删除
          </button>
        ) : null}
      </div>
      {history.length > 0 ? (
        <div className="chart-history">
          {history.slice(-5).map((click, index) => (
            <button
              key={`${click.chart}-${click.value}-${index}`}
              className="chip"
              title="再次高亮这次选择"
              disabled={click.drill}
              onClick={() => !click.drill && onHighlight?.(click.column, click.value)}
            >
              {clickLabel(click)}
            </button>
          ))}
        </div>
      ) : null}
      {charts.length > 0 ? (
        <div className="chart-cards">
          {charts.map((chart) => (
            <article className="chart-card" key={chart.id}>
              <header>
                <strong>{chart.title || "未命名图表"}</strong>
                <span>{chartSummary(chart)} · {themeLabel(chart.theme)}</span>
                {/* The backend reports how many rows it scanned; say it, so a chart on a big
                    sheet reads as a whole-file aggregate rather than a guess. */}
                {data[chart.id]?.rows ? (
                  <span className="hint chart-basis">
                    基于 {data[chart.id].rows.toLocaleString()} 行精确汇总
                  </span>
                ) : null}
                {refBadgeLabel(chart.lines) ? (
                  <span className="hint" title={refLineSummary(chart.lines)}>
                    {refBadgeLabel(chart.lines)}
                  </span>
                ) : null}
                <button
                  className="button-link"
                  disabled={exporting === chart.id}
                  onClick={(event) => {
                    const svg = event.currentTarget.closest("article")?.querySelector("svg");
                    if (!svg) {
                      setExportError("图表还没有渲染完成");
                      return;
                    }
                    setExportError("");
                    setExporting(chart.id);
                    void exportChartPng(svg, chartPngName(path, chart.title || chart.x))
                      .then(() =>
                        setNote(
                          `已导出 PNG。${exportByteNote({ edits: 0, generated: "PNG 图表" })}`,
                        ),
                      )
                      .catch((problem) => setExportError(formatError(problem)))
                      .finally(() => setExporting(""));
                  }}
                >
                  {exporting === chart.id ? "导出中…" : "导出 PNG"}
                </button>
                <button className="button-link" onClick={() => toggleLegend(chart)}>
                  {chart.legend === false ? "显示图例" : "收起图例"}
                </button>
                <button className="button-link" onClick={() => setEditing(chart)}>编辑</button>
                {confirmDelete === chart.id ? (
                  <>
                    <span className="chart-confirm">{deleteConfirmText(chart, chartKindLabel)}</span>
                    <button className="button-link danger" onClick={() => remove(chart.id)}>确认删除</button>
                    <button className="button-link" onClick={() => setConfirmDelete(null)}>取消</button>
                  </>
                ) : (
                  <button className="button-link" onClick={() => setConfirmDelete(chart.id)}>删除</button>
                )}
              </header>
              {exporting === chart.id ? <span className="hint">正在生成 PNG…</span> : null}
              {exportError ? <span className="error">{exportError}</span> : null}
              {chart.legend !== false && data[chart.id] && "series" in data[chart.id] ? (
                <div className="chart-legend">
                  {legendGroups(
                    (data[chart.id] as ChartDataResponse).series,
                    themeColors(chart.theme),
                    `${chart.y}:${chart.agg}`,
                  ).map((item) => (
                    <span className="chart-legend-item" key={item.index}>
                      <i style={{ background: item.color }} />
                      <b className="legend-group-index">{item.index}</b>
                      {item.label}
                    </span>
                  ))}
                </div>
              ) : null}
              <ChartView
                chart={chart}
                grid={grid}
                dataTable={dataTable}
                data={data[chart.id]}
                onPick={(value, shift) => {
                  setHistory((current) =>
                    pushClick(current, {
                      chart: chart.title || chart.x,
                      column: chart.x,
                      value,
                      drill: shift,
                    }),
                  );
                  (shift ? onDrill : onHighlight)?.(chart.x, value);
                }}
              />
            </article>
          ))}
        </div>
      ) : null}
      {inserting || editing ? (
        <ChartDialog
          columns={columns}
          initial={editing}
          onSave={save}
          onClose={() => {
            setInserting(false);
            setEditing(null);
          }}
        />
      ) : null}
      {pane.collapsed || charts.length === 0 || inserting ? null : (
        <span
          className="chart-resize"
          title="拖动改图表高度，双击恢复默认"
          onMouseDown={(event) => {
            event.preventDefault();
            const startY = event.clientY;
            const startHeight = pane.height;
            const move = (moveEvent: MouseEvent) => {
              updatePane((current) => ({
                ...current,
                height: resizeChartFromDrag(startHeight, moveEvent.clientY - startY),
              }));
            };
            const up = () => {
              document.removeEventListener("mousemove", move);
              document.removeEventListener("mouseup", up);
            };
            document.addEventListener("mousemove", move);
            document.addEventListener("mouseup", up);
          }}
          onDoubleClick={() => updatePane((current) => ({ ...current, height: CHART_DEFAULT }))}
        />
      )}
    </section>
  );
}

function ChartView({
  chart,
  grid,
  dataTable,
  data,
  onPick,
}: {
  chart: ChartSpec;
  grid: boolean;
  dataTable?: boolean;
  data?: ChartDataResponse | unknown;
  onPick?: (value: string, shift: boolean) => void;
}) {
  if (!data || typeof data !== "object" || !("series" in data)) {
    return <p className="hint">图表数据不可用：这张表还在读取，或读取失败了——稍等，或用「再看一遍」重读</p>;
  }
  const response = data as ChartDataResponse;
  const series = response.series.slice(0, 3);
  const points = series[0]?.points ?? [];
  const max = Math.max(1, ...series.flatMap((entry) => entry.points.map((p) => Math.abs(p ?? 0))));
  const width = 620;
  const height = 210;
  const left = 44;
  const top = 18;
  const bottom = 34;
  const plotW = width - left - 12;
  const plotH = height - top - bottom;

  if (chart.kind === "pie") {
    const total = points.reduce<number>((sum, point) => sum + Math.abs(point ?? 0), 0) || 1;
    let angle = 0;
    const colors = themeColors(chart.theme);
    return (
      <svg className="chart-svg" viewBox={`0 0 ${width} ${height}`} role="img" aria-label={chart.title}>
        {points.slice(0, 6).map((point, index) => {
          const share = Math.abs(point ?? 0) / total;
          const start = angle;
          angle += share * Math.PI * 2;
          const cx = 130;
          const cy = height / 2 - 8;
          const r = 70;
          const x1 = cx + r * Math.cos(start);
          const y1 = cy + r * Math.sin(start);
          const x2 = cx + r * Math.cos(angle);
          const y2 = cy + r * Math.sin(angle);
          return (
            <path
              key={index}
              d={`M ${cx} ${cy} L ${x1} ${y1} A ${r} ${r} 0 0 1 ${x2} ${y2} Z`}
              fill={colors[index % colors.length]}
              style={{ cursor: "pointer" }}
              onClick={(event) => onPick?.(response.categories[index] ?? "", event.shiftKey)}
            >
              <title>{`${tooltipText(response.categories[index] ?? "", point)} · 点击高亮，Shift 下钻`}</title>
            </path>
          );
        })}
        {response.categories.slice(0, 6).map((category, index) => (
          <g key={category}>
            <rect x={300} y={28 + index * 24} width={12} height={12} fill={colors[index % colors.length]} />
            <text x={318} y={39 + index * 24} fontSize={11}>{category} ({points[index] ?? 0})</text>
          </g>
        ))}
        <text x={width / 2} y={height - 6} textAnchor="middle" fontSize={10} fill="#666">{chart.xTitle || chart.x}</text>
      </svg>
    );
  }

  const groups = Math.max(1, points.length);
  const slot = plotW / groups;
  const barWidth = Math.max(3, Math.min(26, (slot * 0.8) / (series.length || 1)));
  return (
    <>
    <svg className="chart-svg" viewBox={`0 0 ${width} ${height}`} role="img" aria-label={chart.title}>
      <line x1={left} y1={top + plotH} x2={left + plotW} y2={top + plotH} stroke="#888" />
      <line x1={left} y1={top} x2={left} y2={top + plotH} stroke="#888" />
      {grid
        ? gridTicks(plotW, 4).map((offset, index) => (
            <line
              key={`gx-${index}`}
              x1={left + offset}
              y1={top}
              x2={left + offset}
              y2={top + plotH}
              stroke="#ececec"
            />
          ))
        : null}
      {grid
        ? gridTicks(plotH, 3).map((offset, index) => (
            <line
              key={`gy-${index}`}
              x1={left}
              y1={top + offset}
              x2={left + plotW}
              y2={top + offset}
              stroke="#ececec"
            />
          ))
        : null}
      {(chart.lines ?? []).map((value, index) => {
        const y = lineY(value, max, top, plotH);
        return (
          <g key={`line-${index}`}>
            <line x1={left} y1={y} x2={left + plotW} y2={y} stroke="#d14848" strokeDasharray="4 3" />
            <text x={left + plotW - 2} y={y - 3} textAnchor="end" fontSize={9} fill="#d14848">{value}</text>
          </g>
        );
      })}
      {chart.kind === "bar"
        ? series.map((entry, seriesIndex) =>
            entry.points.map((point, index) => {
              const value = point ?? 0;
              const h = (Math.abs(value) / max) * plotH;
              return (
                <g key={`${entry.name}-${index}`}>
                  <rect
                    x={left + index * slot + slot / 2 - (barWidth * series.length) / 2 + seriesIndex * barWidth}
                    y={top + plotH - h}
                    width={barWidth - 1}
                    height={h}
                    fill={themeColors(chart.theme)[seriesIndex % themeColors(chart.theme).length]}
                    style={{ cursor: "pointer" }}
                    onClick={(event) => onPick?.(response.categories[index] ?? "", event.shiftKey)}
                  >
                    <title>{`${tooltipText(response.categories[index] ?? "", value)} · 点击高亮，Shift 下钻`}</title>
                  </rect>
                  {chart.labels !== false && value !== 0 ? (
                    <text
                      x={left + index * slot + slot / 2 - (barWidth * series.length) / 2 + seriesIndex * barWidth + (barWidth - 1) / 2}
                      y={top + plotH - h - 3}
                      textAnchor="middle"
                      fontSize={8}
                      fill="#444"
                    >
                      {formatLabel(value)}
                    </text>
                  ) : null}
                </g>
              );
            }),
          )
        : series.map((entry, seriesIndex) => {
            const color = seriesIndex === 0 ? "#2f6fed" : seriesIndex === 1 ? "#1a9c6b" : "#d9842f";
            return (
              <g key={entry.name}>
                <polyline
                  fill="none"
                  stroke={color}
                  strokeWidth={2}
                  points={entry.points
                    .map((point, index) => {
                      const px = left + index * slot + slot / 2;
                      const py = top + plotH - (Math.abs(point ?? 0) / max) * plotH;
                      return `${px},${py}`;
                    })
                    .join(" ")}
                />
                {chart.markers !== false
                  ? entry.points.map((point, index) => {
                      const px = left + index * slot + slot / 2;
                      const py = top + plotH - (Math.abs(point ?? 0) / max) * plotH;
                      return (
                        <circle
                          key={`${entry.name}-${index}`}
                          cx={px}
                          cy={py}
                          r={markerRadius(entry.points.length)}
                          fill={color}
                          stroke="#fff"
                          strokeWidth={1}
                        >
                          <title>{tooltipText(response.categories[index] ?? "", point)}</title>
                        </circle>
                      );
                    })
                  : null}
              </g>
            );
          })}
      {response.categories.map((category, index) =>
        index % Math.max(1, Math.floor(groups / 8)) === 0 ? (
          <text key={category} x={left + index * slot + slot / 2} y={height - 18} textAnchor="middle" fontSize={9} fill="#666">
            {category.length > 10 ? `${category.slice(0, 9)}…` : category}
          </text>
        ) : null,
      )}
      <text x={width / 2} y={height - 3} textAnchor="middle" fontSize={10} fill="#444">
        {chart.xTitle || chart.x}
      </text>
      <text transform={`translate(10 ${top + plotH / 2}) rotate(-90)`} textAnchor="middle" fontSize={10} fill="#444">
        {chart.yTitle || `${chart.y}:${chart.agg}`}
      </text>
    </svg>
    {dataTable ? (
      (() => {
        const rows = tableRows(response.categories, points);
        if (rows.length === 0) return <p className="hint">这张图没有可列出的数据点。</p>;
        return (
          <table className="chart-data-table" data-chart-rows={rows.length}>
            <thead>
              <tr>
                <th>{chart.xTitle || chart.x}</th>
                <th>{chart.yTitle || `${chart.y}:${chart.agg}`}</th>
                <th>占比</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.category}>
                  <td>{row.category}</td>
                  <td className="num">{valueLabel(row.value)}</td>
                  <td className="num">{shareLabel(row.share)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        );
      })()
    ) : null}
    </>
  );
}
