import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { job, splitColumn, startDedupe } from "../lib/api";
import { dedupeOutputName, defaultDedupeKeys, splitNameHints } from "../lib/clean";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  columns: string[];
  onClose: () => void;
  onSplitApplied: (message: string) => void;
  onOpenFile: (path: string) => void;
}

// Two cleaning steps, both zero-syntax: split one text column on a separator,
// then deduplicate by selected key columns into a derived CSV.
export function CleanDialog({
  path,
  columns,
  onClose,
  onSplitApplied,
  onOpenFile,
}: Props) {
  const [tab, setTab] = useState<"split" | "dedupe">("split");
  const [splitOn, setSplitOn] = useState(columns[0] ?? "");
  const [separator, setSeparator] = useState(" ");
  const [names, setNames] = useState(splitNameHints(columns[0] ?? ""));
  const [keys, setKeys] = useState<string[]>(defaultDedupeKeys(columns));
  const [out] = useState(dedupeOutputName(path));
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    setSplitOn(columns[0] ?? "");
    setNames(splitNameHints(columns[0] ?? ""));
    setKeys(defaultDedupeKeys(columns));
  }, [columns]);

  const runSplit = async () => {
    if (!splitOn || !separator || names.split(",").filter((name) => name.trim()).length < 2) return;
    setBusy(true);
    setError("");
    try {
      const result = await splitColumn({
        path,
        column: splitOn,
        by: separator,
        into: names,
      });
      onSplitApplied(`已分列：${result.description}`);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const runDedupe = async () => {
    setBusy(true);
    setError("");
    setStatus("去重任务已提交…");
    try {
      const started = await startDedupe({ path, out, by: keys.join(",") });
      for (let attempt = 0; attempt < 120; attempt += 1) {
        const state = await job(started.job);
        if (state.state === "done") {
          setStatus(`${state.messages?.join(" · ") ?? "去重完成"} · ${out}`);
          onOpenFile(out);
          return;
        }
        if (state.state === "error" || state.error) {
          throw new Error(state.error || "去重失败");
        }
        setStatus(`去重中… ${Math.round((state.fraction ?? 0) * 100)}%`);
        await new Promise((resolve) => setTimeout(resolve, 400));
      }
      throw new Error("去重超时；任务仍在后台运行");
    } catch (problem) {
      setStatus("");
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const toggleKey = (name: string) => {
    setKeys((current) =>
      current.includes(name) ? current.filter((entry) => entry !== name) : [...current, name],
    );
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog clean-dialog" role="dialog" aria-modal="true" aria-labelledby="clean-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="clean-dialog-title">数据清洗</h2>
        <div className="clean-tabs">
          <button className={tab === "split" ? "chip active" : "chip"} onClick={() => setTab("split")}>
            文本分列
          </button>
          <button className={tab === "dedupe" ? "chip active" : "chip"} onClick={() => setTab("dedupe")}>
            去重
          </button>
        </div>

        {tab === "split" ? (
          <>
            <label>
              要拆分的列
              <select
                value={splitOn}
                onChange={(event) => {
                  setSplitOn(event.target.value);
                  setNames(splitNameHints(event.target.value));
                }}
              >
                {columns.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              分隔符
              <input value={separator} onChange={(event) => setSeparator(event.target.value)} />
            </label>
            <label>
              新列名（逗号分隔，至少两个）
              <input value={names} onChange={(event) => setNames(event.target.value)} />
            </label>
            <div className="clean-actions">
              <button onClick={onClose}>取消</button>
              <button className="primary" disabled={busy} onClick={() => void runSplit()}>
                分列并应用
              </button>
            </div>
          </>
        ) : (
          <>
            <label>
              去重键（按这些列判断重复）
              <div className="clean-keys">
                {columns.map((name) => (
                  <label key={name}>
                    <input
                      type="checkbox"
                      checked={keys.includes(name)}
                      onChange={() => toggleKey(name)}
                    />
                    {name}
                  </label>
                ))}
              </div>
            </label>
            <p className="hint">
              同一组重复里，保留最先出现的那一行，其余的不会写进新表。
            </p>
            <p className="hint">
              输出到新表：{out}（原始文件不变；去重会先套用当前编辑）
            </p>
            <div className="clean-actions">
              <button onClick={onClose}>取消</button>
              <button
                className="primary"
                disabled={busy || keys.length === 0}
                onClick={() => void runDedupe()}
              >
                去重并打开新表
              </button>
            </div>
          </>
        )}

        {status ? <p className="hint">{status}</p> : null}
        {error ? <div className="error">{error}</div> : null}
      </section>
    </div>
  );
}
