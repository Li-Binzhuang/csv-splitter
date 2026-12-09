import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { replaceCells, type ReplaceResponse } from "../lib/api";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  columns: string[];
  onClose: () => void;
  onApplied: (message: string) => void;
}

// Ctrl+H / 编辑菜单：查找值、替换值、列范围、区分大小写、整格匹配。
// Preview and apply both run on the backend; apply is one journal block.
export function ReplaceDialog({ path, columns, onClose, onApplied }: Props) {
  const [find, setFind] = useState("");
  const [value, setValue] = useState("");
  const [column, setColumn] = useState("");
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [exact, setExact] = useState(false);
  const [preview, setPreview] = useState<ReplaceResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = async (dryRun: boolean) => {
    if (!find) return;
    setBusy(true);
    setError("");
    try {
      const result = await replaceCells({
        path,
        find,
        value,
        columns: column || undefined,
        caseSensitive,
        exact,
        preview: dryRun,
      });
      if (dryRun) {
        setPreview(result);
      } else {
        onApplied(
          `替换 ${result.changed} 处${result.truncated ? "（达到上限，未处理完）" : ""}；一次撤销可全部还原`,
        );
      }
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog replace-dialog" role="dialog" aria-modal="true" aria-labelledby="replace-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="replace-dialog-title">查找替换</h2>
        <label>
          查找
          <input autoFocus value={find} onChange={(event) => setFind(event.target.value)} />
        </label>
        <label>
          替换为
          <input value={value} onChange={(event) => setValue(event.target.value)} />
        </label>
        <label>
          列范围
          <select value={column} onChange={(event) => setColumn(event.target.value)}>
            <option value="">所有列</option>
            {columns.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <div className="replace-checks">
          <label>
            <input
              type="checkbox"
              checked={caseSensitive}
              onChange={(event) => setCaseSensitive(event.target.checked)}
            />
            区分大小写
          </label>
          <label>
            <input
              type="checkbox"
              checked={exact}
              onChange={(event) => setExact(event.target.checked)}
            />
            整格匹配
          </label>
        </div>
        {error ? <div className="error">{error}</div> : null}
        {preview ? (
          <div className="replace-preview">
            <p className="hint">
              将替换 {preview.changed} 处（扫描 {preview.scanned} 行）
              {preview.truncated ? "，达到上限未处理完" : ""}
            </p>
            {preview.preview && preview.preview.length > 0 ? (
              <ul>
                {preview.preview.map((sample) => (
                  <li key={`${sample.row}-${sample.column}`}>
                    第 {sample.row} 行 · {sample.column} → {sample.after}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="hint">没有匹配的单元格。</p>
            )}
          </div>
        ) : null}
        <div className="replace-actions">
          <button onClick={onClose}>取消</button>
          <button onClick={() => void run(true)} disabled={busy || !find}>
            预览
          </button>
          <button className="primary" onClick={() => void run(false)} disabled={busy || !find}>
            全部替换
          </button>
        </div>
      </section>
    </div>
  );
}
