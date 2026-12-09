import { DialogKeys } from "./DialogKeys";
import { resetConfirm, resetSummary, VIEW_RESET_ITEMS } from "../lib/viewreset";

interface Props {
  onApply: () => void;
  onClose: () => void;
}

// Confirm before dropping every view preference. Filters/sort/widths/height are
// never data changes, so the journal is untouched.
export function ResetViewDialog({ onApply, onClose }: Props) {
  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog reset-view-dialog" role="dialog" aria-modal="true" aria-labelledby="reset-view-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="reset-view-dialog-title">重置全部视图</h2>
        <p className="hint">{resetConfirm()}</p>
        <ul className="reset-view-list">
          {VIEW_RESET_ITEMS.map((item) => (
            <li key={item.key}>{item.label}</li>
          ))}
        </ul>
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" onClick={onApply}>
            {resetSummary()}
          </button>
        </div>
      </section>
    </div>
  );
}
