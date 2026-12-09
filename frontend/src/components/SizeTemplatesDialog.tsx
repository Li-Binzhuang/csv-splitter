import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { sizeSummary, type SizeTemplate } from "../lib/sizetemplate";

interface Props {
  templates: SizeTemplate[];
  widths: Record<string, number>;
  height: number | null;
  onSave: (name: string, widths: Record<string, number>, height: number | null) => void;
  onApply: (template: SizeTemplate) => void;
  onDelete: (name: string) => void;
  onClose: () => void;
}

// Save the current column widths and row height as a named template; applying
// one writes the same stores as manual drags.
export function SizeTemplatesDialog({
  templates,
  widths,
  height,
  onSave,
  onApply,
  onDelete,
  onClose,
}: Props) {
  const [name, setName] = useState("");

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog size-dialog" role="dialog" aria-modal="true" aria-labelledby="size-templates-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="size-templates-dialog-title">尺寸模板</h2>
        <p className="hint">
          当前 {Object.keys(widths).length} 列宽 · 行高 {height === null ? "自动" : `${height}px`}
        </p>
        <div className="dialog-grid">
          <input value={name} placeholder="模板名，如：交付视图" onChange={(event) => setName(event.target.value)} />
          <button
            className="primary"
            disabled={!name.trim()}
            onClick={() => {
              onSave(name.trim(), widths, height);
              setName("");
            }}
          >
            保存当前尺寸
          </button>
        </div>
        {templates.length === 0 ? (
          <p className="hint">还没有尺寸模板。</p>
        ) : (
          <div className="groups-list">
            {templates.map((template) => (
              <div className="group-item" key={template.name}>
                <strong>{template.name}</strong>
                <span className="hint">{sizeSummary(template)}</span>
                <button className="button-link" onClick={() => onApply(template)}>
                  套用
                </button>
                <button className="button-link" onClick={() => onDelete(template.name)}>
                  删除
                </button>
              </div>
            ))}
          </div>
        )}
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
