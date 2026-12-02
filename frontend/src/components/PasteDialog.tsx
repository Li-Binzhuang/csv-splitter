import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { applyTransaction, previewEdit } from "../lib/api";
import { formatError } from "../lib/errors";
import { buildPastePlan, type PastePlan } from "../lib/paste";

interface Props {
  path: string;
  row: number;
  col: number;
  columns: string[];
  total: number;
  onClose: () => void;
  onApplied: (message: string) => void;
}

// Multi-row paste: text is planned as transaction `set:` ops, shown as a preview
// (affected cells), then applied once so a single undo restores it.
export function PasteDialog({ path, row, col, columns, total, onClose, onApplied }: Props) {
  const [text, setText] = useState("");
  const [plan, setPlan] = useState<PastePlan | null>(null);
  const [preview, setPreview] = useState<string>("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const planNow = () => {
    const next = buildPastePlan(text, row, col, columns, total);
    setPlan(next);
    setError(next.error ?? "");
    setPreview("");
    return next;
  };

  const doPreview = async () => {
    const next = planNow();
    if (next.error) return;
    setBusy(true);
    try {
      const result = await previewEdit(path, next.ops);
      setPreview(
        `${next.rows} row(s) × ${next.cols} column(s) · ${next.cells} cell(s) · affected rows ${result.affectedRows}`,
      );
    } catch (problem) {
      setPreview("");
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const apply = async () => {
    const next = planNow();
    if (next.error) return;
    setBusy(true);
    setError("");
    try {
      const result = await applyTransaction(path, next.ops);
      onApplied(`pasted ${next.cells} cell(s) in one transaction (${result.applied ?? 0} operation(s))`);
      onClose();
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2>粘贴</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <p className="hint">
          paste into row {row + 1}, column {columns[col] ?? "?"} · tab-separated rows become one transaction
        </p>
        <textarea
          className="paste-box"
          value={text}
          placeholder="从电子表格粘贴行（制表符分隔）"
          onChange={(event) => setText(event.target.value)}
          rows={6}
        />
        <div className="report-controls">
          <button onClick={() => void doPreview()} disabled={busy || text.trim() === ""}>
            预览
          </button>
          <button onClick={() => void apply()} disabled={busy || text.trim() === ""}>
            确认写入
          </button>
          {plan && !plan.error ? (
            <span className="matched">
              {plan.rows} row(s) × {plan.cols} column(s) · {plan.cells} cell(s)
            </span>
          ) : null}
        </div>
        {preview ? <p className="hint">{preview}</p> : null}
        {error ? <div className="error">{error}</div> : null}
        <p className="hint">
          一次提交：撤销一次就能还原所有粘贴的单元格。
        </p>
      </section>
    </div>
  );
}
