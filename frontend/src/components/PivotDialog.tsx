import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { groupBy, pivot, type PivotResponse } from "../lib/api";
import { formatError } from "../lib/errors";
import {
  AGG_OPS,
  addRowField,
  addValue,
  aggSpec,
  pivotBrief,
  removeRowField,
  removeValue,
  type AggOp,
  aggOpLabel,
  type ValueField,
} from "../lib/pivotbuild";
import { buildCsv, summaryFilename, summaryLabel } from "../lib/pivotcsv";
import { dropField, type PivotZone } from "../lib/pivotdrop";
import { exportChartPng, chartPngName } from "../lib/chartexport";
import { exportByteNote } from "../lib/exportbytes";
import {
  pivotChartPixelLabel,
  pivotChartPoints,
  pivotChartSvg,
} from "../lib/pivotchart";

interface Props {
  path: string;
  columns: string[];
  onClose: () => void;
}

// Field-list pivot builder: assign columns to rows, one optional column axis, and
// value fields with an aggregate picked from a dropdown. `/pivot` does the maths.
function byLabel(rows: readonly string[]): string {
  return rows.length === 0 ? "全部行" : `按 ${rows.join("、")}`;
}

export function PivotDialog({ path, columns, onClose }: Props) {
  const [rows, setRows] = useState<string[]>([]);
  const [cols, setCols] = useState("");
  const [values, setValues] = useState<ValueField[]>([]);
  const [column, setColumn] = useState(columns[0] ?? "");
  const [op, setOp] = useState<AggOp>("sum");
  const [result, setResult] = useState<PivotResponse | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [dragging, setDragging] = useState("");
  const [chartNote, setChartNote] = useState("");

  const drop = (zone: PivotZone, event: React.DragEvent) => {
    event.preventDefault();
    const field = event.dataTransfer.getData("text/plain") || dragging;
    setDragging("");
    if (!field) return;
    const next = dropField({ rows, cols, values }, zone, field, op);
    setRows(next.rows);
    setCols(next.cols);
    setValues(next.values);
  };

  const run = async () => {
    if (values.length === 0) {
      setError("至少加一个值字段");
      return;
    }
    setBusy(true);
    setError("");
    try {
      // Without a column axis this is a plain group-by; with one it is a cross-tab.
      const response = cols
        ? await pivot({
            path,
            rows: rows.join(","),
            values: aggSpec(values),
            cols,
          })
        : await groupBy({ path, by: rows.join(","), agg: aggSpec(values) });
      setResult(response);
    } catch (problem) {
      setResult(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog pivot" role="dialog" aria-modal="true" aria-labelledby="pivot-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="pivot-dialog-title">透视表</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <div className="pivot-source">
          <span className="hint">把字段拖到行 / 列 / 值：</span>
          {columns.map((entry) => (
            <span
              key={entry}
              className="pivot-field"
              draggable
              onDragStart={(event) => {
                setDragging(entry);
                event.dataTransfer.setData("text/plain", entry);
                event.dataTransfer.effectAllowed = "copy";
              }}
              onDragEnd={() => setDragging("")}
            >
              {entry}
            </span>
          ))}
        </div>

        <div className="pivot-fields">
          <section
            className={dragging ? "pivot-drop" : undefined}
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => drop("rows", event)}
          >
            <h3>行（拖入）</h3>
            <ul>
              {rows.map((entry) => (
                <li key={entry}>
                  <span>{entry}</span>
                  <button className="link-button" onClick={() => setRows(removeRowField(rows, entry))}>
                    移除
                  </button>
                </li>
              ))}
              {rows.length === 0 ? <li className="hint">下面挑一个字段</li> : null}
            </ul>
          </section>
          <section
            className={dragging ? "pivot-drop" : undefined}
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => drop("columns", event)}
          >
            <h3>列（拖入）</h3>
            <select value={cols} onChange={(event) => setCols(event.target.value)}>
              <option value="">（不按列展开）</option>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </section>
          <section
            className={dragging ? "pivot-drop" : undefined}
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => drop("values", event)}
          >
            <h3>值（拖入后按当前方式汇总）</h3>
            <ul>
              {values.map((entry) => (
                <li key={entry.column}>
                  <span>
                    {entry.column} · {aggOpLabel(entry.op)}
                  </span>
                  <button
                    className="link-button"
                    onClick={() => setValues(removeValue(values, entry.column))}
                  >
                    移除
                  </button>
                </li>
              ))}
              {values.length === 0 ? <li className="hint">还没有值字段</li> : null}
            </ul>
          </section>
        </div>

        <div className="dialog-grid">
          <label>
            字段
            <select value={column} onChange={(event) => setColumn(event.target.value)}>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
          <label>
            汇总
            <select value={op} onChange={(event) => setOp(event.target.value as AggOp)}>
              {AGG_OPS.map((entry) => (
                <option key={entry} value={entry}>
                  {aggOpLabel(entry)}
                </option>
              ))}
            </select>
          </label>
          <button onClick={() => setRows(addRowField(rows, column))} disabled={!column}>
            加为行
          </button>
          <button onClick={() => setValues(addValue(values, column, op))} disabled={!column}>
            加为值
          </button>
          <button onClick={() => setCols(column)} disabled={!column}>
            用为列
          </button>
        </div>

        <p className="hint">{pivotBrief(rows, cols, values)}</p>
        {error ? <div className="error">{error}</div> : null}

        {result ? (
          <div className="pivot-result">
            <table className="book-table">
              <thead>
                <tr>
                  {result.columns.map((entry) => (
                    <th key={entry}>{entry}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {result.rows.slice(0, 30).map((row, index) => (
                  <tr key={index}>
                    {row.map((cell, cellIndex) => (
                      <td key={cellIndex}>{cell}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
            {result.rows.length > 30 ? (
              <p className="hint">{summaryLabel(result.rows.length, result.columns.length)}，这里显示前 30 行</p>
            ) : null}
            <div className="report-controls">
              <button
                className="button-link"
                onClick={() => {
                  const text = buildCsv(result.columns, result.rows);
                  const blob = new Blob([text], { type: "text/csv;charset=utf-8" });
                  const href = URL.createObjectURL(blob);
                  const anchor = document.createElement("a");
                  anchor.href = href;
                  anchor.download = summaryFilename(path);
                  anchor.click();
                  URL.revokeObjectURL(href);
                }}
              >
                下载汇总 CSV
              </button>
              <button
                className="button-link"
                onClick={() => void navigator.clipboard?.writeText(buildCsv(result.columns, result.rows))}
              >
                复制汇总
              </button>
              <button
                className="button-link"
                title="把这份汇总画成柱状图并导出 PNG"
                onClick={() => {
                  void (async () => {
                    const points = pivotChartPoints(result.columns, result.rows);
                    if (points.length === 0) {
                      setChartNote("结果里没有可画成图的数值列");
                      return;
                    }
                    const title = `${byLabel(rows)} × ${values.map((value) => value.column).join("、")}`;
                    const svgText = pivotChartSvg(points, { title });
                    const host = document.createElement("div");
                    host.innerHTML = svgText;
                    const svg = host.querySelector("svg");
                    if (!svg) {
                      setChartNote("图表生成失败");
                      return;
                    }
                    try {
                      const bytes = await exportChartPng(svg, chartPngName(path, title));
                      setChartNote(
                        `已导出 PNG：${Math.max(1, Math.round(bytes / 1024))} kB · ${pivotChartPixelLabel()} 像素。${exportByteNote({ edits: 0, generated: "PNG 图表" })}`,
                      );
                    } catch (problem) {
                      setChartNote(formatError(problem));
                    } finally {
                      host.remove();
                    }
                  })();
                }}
              >
                导出 PNG
              </button>
              {chartNote ? <span className="hint">{chartNote}</span> : null}
            </div>
          </div>
        ) : null}

        <footer className="dialog-actions">
          <button onClick={() => void run()} disabled={busy}>
            {busy ? "正在汇总…" : "生成透视表"}
          </button>
        </footer>
      </section>
    </div>
  );
}
