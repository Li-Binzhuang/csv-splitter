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
      onApplied(`已把 ${next.cells} 个单元格作为一笔写入（${result.applied ?? 0} 步）`);
      onClose();
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="paste-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="paste-dialog-title">粘贴</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <p className="hint">
          从第 {row + 1} 行「{columns[col] ?? "?"}」列开始粘贴 · 一段制表符分隔的行算一笔写入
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
              {plan.rows} 行 × {plan.cols} 列 · 共 {plan.cells} 格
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
