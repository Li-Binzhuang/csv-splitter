import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { noteSummary } from "../lib/colnotes";

interface Props {
  columns: string[];
  notes: Record<string, string>;
  onSave: (notes: Record<string, string>) => void;
  onClose: () => void;
}

// Batch-edit one description per column; saving replaces the sheet's notes.
export function ColumnNotesDialog({ columns, notes, onSave, onClose }: Props) {
  const [draft, setDraft] = useState<Record<string, string>>(() => ({ ...notes }));

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog notes-dialog" role="dialog" aria-modal="true" aria-labelledby="column-notes-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="column-notes-dialog-title">列说明</h2>
        <p className="hint">{noteSummary(draft)}（仅文档用途，不改数据）</p>
        <div className="notes-list">
          {columns.map((column) => (
            <label className="note-row" key={column}>
              <span>{column}</span>
              <input
                value={draft[column] ?? ""}
                placeholder="例如：金额（元）"
                onChange={(event) => setDraft({ ...draft, [column]: event.target.value })}
              />
            </label>
          ))}
        </div>
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button
            className="primary"
            onClick={() => {
              const cleaned: Record<string, string> = {};
              for (const [column, text] of Object.entries(draft)) {
                if (text.trim() !== "") cleaned[column] = text.trim();
              }
              onSave(cleaned);
              onClose();
            }}
          >
            保存说明
          </button>
        </div>
      </section>
    </div>
  );
}
