import { DialogKeys } from "./DialogKeys";
import { SIZE_RESET_ITEMS, sizeResetConfirm, sizeResetDone, sizeResetSummary } from "../lib/sizeconfirm";

interface Props {
  onApply: () => void;
  onClose: () => void;
}

// Confirm clearing manual widths and row height without touching filters or data.
export function ResetSizeDialog({ onApply, onClose }: Props) {
  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog reset-size-dialog" role="dialog" aria-modal="true" aria-labelledby="reset-size-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="reset-size-dialog-title">尺寸复位</h2>
        <p className="hint">{sizeResetConfirm()}</p>
        <ul className="reset-view-list">
          {SIZE_RESET_ITEMS.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
        <p className="hint">{sizeResetDone()} 后由「自适应列宽」重新测量。</p>
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" data-primary onClick={onApply}>
            {sizeResetSummary()}
          </button>
        </div>
      </section>
    </div>
  );
}
