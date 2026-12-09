import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { DEFAULT_TEMPLATE, sheetStem, templatePreview } from "../lib/exportname";

interface Props {
  path: string;
  template: string;
  onSave: (template: string) => void;
  onClose: () => void;
}

// Choose the download filename pattern; variables are filled per export.
export function ExportNameDialog({ path, template, onSave, onClose }: Props) {
  const [draft, setDraft] = useState(template || DEFAULT_TEMPLATE);
  const stem = sheetStem(path);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog exportname-dialog" role="dialog" aria-modal="true" aria-labelledby="export-name-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="export-name-dialog-title">导出命名</h2>
        <label>
          文件名模板
          <input value={draft} onChange={(event) => setDraft(event.target.value)} />
        </label>
        <p className="hint">可用变量：{"{sheet}"} {"{date}"} {"{time}"} {"{rows}"}；扩展名自动追加。</p>
        <p className="hint">预览：{templatePreview(draft, stem)}</p>
        <div className="clean-actions">
          <button onClick={() => setDraft(DEFAULT_TEMPLATE)}>恢复默认</button>
          <button onClick={onClose}>取消</button>
          <button
            className="primary"
            onClick={() => {
              onSave(draft.trim() || DEFAULT_TEMPLATE);
              onClose();
            }}
          >
            保存模板
          </button>
        </div>
      </section>
    </div>
  );
}
