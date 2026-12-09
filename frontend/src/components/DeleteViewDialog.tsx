import { DialogKeys } from "./DialogKeys";
import { deleteViewItemCount, deleteViewPrompt } from "../lib/viewdelete";

interface Props {
  name: string;
  onConfirm: () => void;
  onClose: () => void;
}

// Delete a named view only after confirming its name.
export function DeleteViewDialog({ name, onConfirm, onClose }: Props) {
  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="delete-view-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="delete-view-dialog-title">删除命名视图</h2>
        <p className="hint">{deleteViewPrompt(name)}</p>
        <ul className="reset-view-list">
          <li>{name}</li>
        </ul>
        <p className="hint">确认项：{deleteViewItemCount()}</p>
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" onClick={onConfirm}>删除</button>
        </div>
      </section>
    </div>
  );
}
