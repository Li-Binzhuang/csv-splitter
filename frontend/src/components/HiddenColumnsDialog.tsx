import { DialogKeys } from "./DialogKeys";
import { hiddenPreview, previewSummary, restoreAllLabel } from "../lib/hiddenpreview";

interface Props {
  hidden: string[];
  onRestore: () => void;
  onClose: () => void;
}

// Confirm restoring every hidden column after previewing the exact names.
export function HiddenColumnsDialog({ hidden, onRestore, onClose }: Props) {
  const preview = hiddenPreview(hidden);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog hidden-dialog" role="dialog" aria-modal="true" aria-labelledby="hidden-columns-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="hidden-columns-dialog-title">隐藏列预览</h2>
        <p className="hint">{previewSummary(preview)}</p>
        <ul className="hidden-list">
          {preview.names.map((name) => (
            <li key={name}>{name}</li>
          ))}
        </ul>
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" disabled={preview.count === 0} onClick={onRestore}>
            {restoreAllLabel(preview)}
          </button>
        </div>
      </section>
    </div>
  );
}
