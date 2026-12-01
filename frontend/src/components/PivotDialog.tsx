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
  type ValueField,
} from "../lib/pivotbuild";
import { buildCsv, summaryFilename, summaryLabel } from "../lib/pivotcsv";
import { dropField, type PivotZone } from "../lib/pivotdrop";
import { exportChartPng, chartPngName } from "../lib/chartexport";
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
      setError("add at least one value field");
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
      <section className="dialog pivot" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>group &amp; summarize</h2>
          <button className="link-button" onClick={onClose}>
            close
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
            <h3>rows（拖入）</h3>
            <ul>
              {rows.map((entry) => (
                <li key={entry}>
                  <span>{entry}</span>
                  <button className="link-button" onClick={() => setRows(removeRowField(rows, entry))}>
                    remove
                  </button>
                </li>
              ))}
              {rows.length === 0 ? <li className="hint">pick a field below</li> : null}
            </ul>
          </section>
          <section
            className={dragging ? "pivot-drop" : undefined}
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => drop("columns", event)}
          >
            <h3>columns（拖入）</h3>
            <select value={cols} onChange={(event) => setCols(event.target.value)}>
              <option value="">(none)</option>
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
            <h3>values（拖入按当前聚合）</h3>
            <ul>
              {values.map((entry) => (
                <li key={entry.column}>
                  <span>
                    {entry.column} · {entry.op}
                  </span>
                  <button
                    className="link-button"
                    onClick={() => setValues(removeValue(values, entry.column))}
                  >
                    remove
                  </button>
                </li>
              ))}
              {values.length === 0 ? <li className="hint">no value fields yet</li> : null}
            </ul>
          </section>
        </div>

        <div className="dialog-grid">
          <label>
            field
            <select value={column} onChange={(event) => setColumn(event.target.value)}>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
          <label>
            summarize
            <select value={op} onChange={(event) => setOp(event.target.value as AggOp)}>
              {AGG_OPS.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
          <button onClick={() => setRows(addRowField(rows, column))} disabled={!column}>
            add as row
          </button>
          <button onClick={() => setValues(addValue(values, column, op))} disabled={!column}>
            add as value
          </button>
          <button onClick={() => setCols(column)} disabled={!column}>
            use as column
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
              <p className="hint">{summaryLabel(result.rows.length, result.columns.length)}, first 30 shown</p>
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
                        `已导出 PNG：${Math.max(1, Math.round(bytes / 1024))} kB · ${pivotChartPixelLabel()} 像素`,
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
            summarize
          </button>
        </footer>
      </section>
    </div>
  );
}
