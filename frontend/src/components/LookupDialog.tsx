import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { job, schema, startLookup } from "../lib/api";
import { lookupHint, lookupOutputName, lookupReady } from "../lib/lookup";
import { formatError } from "../lib/errors";
import {
  lookupStatusText,
  missingClause,
  parseLookupCounts,
  parseOverwritten,
} from "../lib/lookupreport";

interface Props {
  path: string;
  files: string[];
  onClose: () => void;
  onOpenFile: (path: string, clause?: string) => void;
}

async function waitForJobMessages(id: string, onProgress: (text: string) => void): Promise<string[]> {
  for (let attempt = 0; attempt < 600; attempt += 1) {
    const state = await job(id);
    if (state.state === "done") return state.messages ?? [];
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
  const [missing, setMissing] = useState<number | null>(null);
  const [outputColumns, setOutputColumns] = useState<string[]>([]);
  const [done, setDone] = useState(false);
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
      const messages = await waitForJobMessages(started.job, setStatus);
      // 后端把 summary 的三个数字发过来了：把「几行没配上」写进这句话，而不是让用户自己去数 #N/A。
      const counts = parseLookupCounts(messages);
      const overwritten = parseOverwritten(messages);
      // 输出表追加了哪些列：源列名 + 可能被改成 `<name>_ref` 的写法。
      setOutputColumns(take.flatMap((name) => [name, `${name}_ref`]));
      setStatus(lookupStatusText(out, counts, overwritten));
      setMissing(counts?.missing ?? null);
      // 不自动关：这句话和「只看没匹配的 N 行」都在这个对话框里，关掉就等于白说（实测就是这样丢的）。
      setDone(true);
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
        {done ? (
          <div className="clean-actions">
            <button onClick={() => onOpenFile(out)}>打开结果表</button>
            {missing !== null && missing > 0 ? (
              <button
                className="primary"
                onClick={() => {
                  // 子句要落在**输出表**的列名上：重名时输出列会变成 `<name>_ref`。
                  onOpenFile(out, missingClause(take, outputColumns) ?? undefined);
                }}
              >
                只看没匹配的 {missing} 行
              </button>
            ) : null}
          </div>
        ) : null}
        {error ? <div className="error">{error}</div> : null}
      </section>
    </div>
  );
}
