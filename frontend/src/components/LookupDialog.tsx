import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { job, schema, startLookup } from "../lib/api";
import { lookupHint, lookupOutputName, lookupReady } from "../lib/lookup";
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
    onProgress(`处理中… ${Math.round((state.fraction ?? 0) * 100)}%`);
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error("任务超时；后台仍在运行");
}

// VLOOKUP-style join with no formula syntax: pick the key here, the source
// sheet and its key, then checkbox the columns to bring over.
export function LookupDialog({ path, files, onClose, onOpenFile }: Props) {
  const [targetColumns, setTargetColumns] = useState<string[]>([]);
  const [key, setKey] = useState("");
  const [source, setSource] = useState(files.find((name) => name !== path) ?? "");
  const [sourceColumns, setSourceColumns] = useState<string[]>([]);
  const [refKey, setRefKey] = useState("");
  const [take, setTake] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const out = lookupOutputName(path);

  useEffect(() => {
    let alive = true;
    schema(path)
      .then((sheet) => {
        if (!alive) return;
        const names = sheet.columns.map((column) => column.name);
        setTargetColumns(names);
        setKey((current) => current || names[0] || "");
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
    schema(source)
      .then((sheet) => {
        if (!alive) return;
        const names = sheet.columns.map((column) => column.name);
        setSourceColumns(names);
        setRefKey((current) => current || names[0] || "");
        setTake([]);
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [source]);

  const toggle = (name: string) => {
    setTake((current) =>
      current.includes(name) ? current.filter((entry) => entry !== name) : [...current, name],
    );
  };

  const run = async () => {
    setBusy(true);
    setError("");
    try {
      const started = await startLookup({ path, key, from: source, refKey, get: take, out });
      const message = await waitForJob(started.job, setStatus);
      setStatus(`已生成 ${out}：${message}（匹配不到的行显示 #N/A）`);
      onOpenFile(out);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog lookup-dialog" role="dialog" aria-modal="true" aria-labelledby="lookup-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="lookup-dialog-title">跨表引用列</h2>
        <label>
          本表的键列
          <select value={key} onChange={(event) => setKey(event.target.value)}>
            {targetColumns.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          源表
          <select value={source} onChange={(event) => setSource(event.target.value)}>
            {files.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          源表的键列
          <select value={refKey} onChange={(event) => setRefKey(event.target.value)}>
            {sourceColumns.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          带过来的列
          <div className="lookup-columns">
            {sourceColumns.map((name) => (
              <label key={name}>
                <input type="checkbox" checked={take.includes(name)} onChange={() => toggle(name)} />
                {name}
              </label>
            ))}
          </div>
        </label>
        <p className="hint">
          {lookupHint(take)} → {out}（两张原始表都不变）
        </p>
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button
            className="primary"
            disabled={busy || !lookupReady(key, source, refKey, take)}
            onClick={() => void run()}
          >
            生成并打开
          </button>
        </div>
        {status ? <p className="hint">{status}</p> : null}
        {error ? <div className="error">{error}</div> : null}
      </section>
    </div>
  );
}
