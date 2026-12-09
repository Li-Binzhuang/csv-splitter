import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { concatFiles, job, sheet as sheetMeta } from "../lib/api";
import { headerCheck, importHint, importOutputName, importSummary } from "../lib/importfile";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  files: string[];
  onClose: () => void;
  onOpenFile: (path: string) => void;
}

async function waitForJob(id: string, onProgress: (text: string) => void): Promise<string> {
  for (let attempt = 0; attempt < 600; attempt += 1) {
    const state = await job(id);
    if (state.state === "done") return state.messages?.join(" · ") ?? "完成";
    if (state.state === "error" || state.error) throw new Error(state.error || "任务失败");
    onProgress(`导入中… ${Math.round((state.fraction ?? 0) * 100)}%`);
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error("任务超时；后台仍在运行");
}

// Append one compatible CSV to the current sheet. Compatibility is checked by
// header names; the join itself is the backend /concat job, not a front-end copy.
export function ImportDialog({ path, files, onClose, onOpenFile }: Props) {
  const [source, setSource] = useState(files[0] ?? "");
  const [targetColumns, setTargetColumns] = useState<string[]>([]);
  const [targetRows, setTargetRows] = useState(0);
  const [sourceColumns, setSourceColumns] = useState<string[]>([]);
  const [sourceRows, setSourceRows] = useState(0);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const out = importOutputName(path);
  const check = headerCheck(targetColumns, sourceColumns);

  useEffect(() => {
    let alive = true;
    sheetMeta(path)
      .then((meta) => {
        if (!alive) return;
        setTargetColumns(meta.columns);
        setTargetRows(meta.rows);
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  useEffect(() => {
    if (!source) return;
    let alive = true;
    sheetMeta(source)
      .then((meta) => {
        if (!alive) return;
        setSourceColumns(meta.columns);
        setSourceRows(meta.rows);
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [source]);

  const run = async () => {
    setBusy(true);
    setError("");
    try {
      const started = await concatFiles({ paths: [path, source], out });
      const message = await waitForJob(started.job, setStatus);
      setStatus(`${importSummary(targetRows, sourceRows, targetRows + sourceRows)} · ${message}`);
      onOpenFile(out);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog import-dialog" role="dialog" aria-modal="true" aria-labelledby="import-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="import-dialog-title">导入追加</h2>
        <label>
          选择要导入的 CSV
          <select value={source} onChange={(event) => setSource(event.target.value)}>
            {files.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <p className="hint">
          本表 {targetColumns.length} 列 / {targetRows.toLocaleString()} 行；源表{" "}
          {sourceColumns.length} 列 / {sourceRows.toLocaleString()} 行
        </p>
        <p className={check.ok ? "hint" : "error"}>{importHint(targetColumns, sourceColumns)}</p>
        <p className="hint">
          {check.ok
            ? `${importSummary(targetRows, sourceRows, targetRows + sourceRows)} → ${out}（原表不变）`
            : "表头需完全一致；不一致请先用合并/引用列生成同构表"}
        </p>
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" disabled={busy || !check.ok} onClick={() => void run()}>
            追加并打开
          </button>
        </div>
        {status ? <p className="hint">{status}</p> : null}
        {error ? <div className="error">{error}</div> : null}
      </section>
    </div>
  );
}
