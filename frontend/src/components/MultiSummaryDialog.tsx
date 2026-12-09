import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { concatFiles, groupBy, job, schema, sheet as sheetMeta, type PivotResponse } from "../lib/api";
import { AGG_OPS, aggOpLabel, type AggOp } from "../lib/pivotbuild";
import { defaultSummaryFiles, summaryFileName, summaryMessage, summaryReady, totalOf } from "../lib/multisum";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  files: string[];
  onClose: () => void;
}

async function waitForJob(id: string, onProgress: (text: string) => void): Promise<string> {
  for (let attempt = 0; attempt < 600; attempt += 1) {
    const state = await job(id);
    if (state.state === "done") return state.messages?.join(" · ") ?? "完成";
    if (state.state === "error" || state.error) throw new Error(state.error || "任务失败");
    onProgress(`合并中… ${Math.round((state.fraction ?? 0) * 100)}%`);
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error("任务超时；后台仍在运行");
}

// Check several same-shaped CSVs, merge them with /concat, then ask the backend
// for one groupby summary. No front-end aggregation and no input files changed.
export function MultiSummaryDialog({ path, files, onClose }: Props) {
  const [selected, setSelected] = useState<string[]>(() => defaultSummaryFiles(files));
  const [columns, setColumns] = useState<string[]>([]);
  const [group, setGroup] = useState<string[]>([]);
  const [value, setValue] = useState("");
  const [op, setOp] = useState<AggOp>("sum");
  const [result, setResult] = useState<PivotResponse | null>(null);
  const [mergedRows, setMergedRows] = useState(0);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    schema(path)
      .then((sheet) => {
        if (!alive) return;
        const names = sheet.columns.map((column) => column.name);
        setColumns(names);
        setGroup((current) => (current.length > 0 ? current : names.slice(0, 1)));
        setValue((current) => current || names.find((name) => name !== names[0]) || names[0] || "");
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  const toggle = (name: string) => {
    setSelected((current) =>
      current.includes(name) ? current.filter((entry) => entry !== name) : [...current, name],
    );
  };

  const run = async () => {
    setBusy(true);
    setError("");
    setStatus("合并所选表…");
    try {
      const out = summaryFileName(selected);
      const started = await concatFiles({ paths: selected, out });
      const message = await waitForJob(started.job, setStatus);
      const meta = await sheetMeta(out);
      setMergedRows(meta.rows);
      setStatus(`${message} · 合并 ${meta.rows} 行，汇总中…`);
      const summary = await groupBy({
        path: out,
        by: group.join(","),
        agg: `${value}:${op}`,
      });
      setResult(summary);
      setStatus(summaryMessage(meta.rows, summary.rows.length));
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog multi-dialog" role="dialog" aria-modal="true" aria-labelledby="multi-summary-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="multi-summary-dialog-title">多表汇总</h2>
        <label>
          选择同构表（≥2）
          <div className="merge-files">
            {files.map((name) => (
              <label key={name}>
                <input type="checkbox" checked={selected.includes(name)} onChange={() => toggle(name)} />
                {name}
              </label>
            ))}
          </div>
        </label>
        <div className="dialog-grid">
          <label>
            分组列
            <select
              multiple
              value={group}
              onChange={(event) => setGroup(Array.from(event.target.selectedOptions).map((o) => o.value))}
            >
              {columns.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label>
            汇总列
            <select value={value} onChange={(event) => setValue(event.target.value)}>
              {columns.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label>
            聚合
            <select value={op} onChange={(event) => setOp(event.target.value as AggOp)}>
              {AGG_OPS.map((entry) => (
                <option key={entry} value={entry}>
                  {aggOpLabel(entry)}
                </option>
              ))}
            </select>
          </label>
        </div>
        <p className="hint">
          {selected.length < 2 ? "至少选择两份表" : `将合并 ${selected.length} 份表后按 ${group.join("、")} 汇总`} → multi-summary.csv
        </p>
        {result ? (
          <div className="pivot-result">
            <p className="hint">{summaryMessage(mergedRows, result.rows.length)}</p>
            <table className="book-table">
              <thead>
                <tr>
                  {result.columns.map((column) => (
                    <th key={column}>{column}</th>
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
            <p className="hint">汇总计数合计：{totalOf(result.rows).toLocaleString()}（应与合并行数一致时选 count）</p>
          </div>
        ) : null}
        {status ? <p className="hint">{status}</p> : null}
        {error ? <div className="error">{error}</div> : null}
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
          <button
            className="primary"
            disabled={busy || !summaryReady(selected, group, value)}
            onClick={() => void run()}
          >
            合并并汇总
          </button>
        </div>
      </section>
    </div>
  );
}
