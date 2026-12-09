import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { snapshotSummary, type WorkspaceSnapshot } from "../lib/workspace";

interface Props {
  snapshots: WorkspaceSnapshot[];
  current: Omit<WorkspaceSnapshot, "name">;
  onClose: () => void;
  onSave: (name: string, snapshot: Omit<WorkspaceSnapshot, "name">) => void;
  onApply: (snapshot: WorkspaceSnapshot) => void;
  onDelete: (name: string) => void;
}

// Save/apply/delete named workspaces for this sheet: widths, frozen columns,
// filters and charts, restored without touching the data.
export function WorkspaceDialog({
  snapshots,
  current,
  onClose,
  onSave,
  onApply,
  onDelete,
}: Props) {
  const [name, setName] = useState("");

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog workspace-dialog" role="dialog" aria-modal="true" aria-labelledby="workspace-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="workspace-dialog-title">工作区快照</h2>
        <label>
          保存当前视图为
          <input
            value={name}
            placeholder="例如：交付视图"
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && name.trim()) onSave(name.trim(), current);
            }}
          />
        </label>
        <p className="hint">{snapshotSummary({ ...current, name })}</p>
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
          <button
            className="primary"
            disabled={!name.trim()}
            onClick={() => onSave(name.trim(), current)}
          >
            保存快照
          </button>
        </div>
        <div className="workspace-list">
          {snapshots.length === 0 ? (
            <p className="hint">这个表还没有快照。</p>
          ) : (
            snapshots.map((snapshot) => (
              <article key={snapshot.name} className="workspace-item">
                <div>
                  <strong>{snapshot.name}</strong>
                  <span className="hint">{snapshotSummary(snapshot)}</span>
                </div>
                <button className="button-link" onClick={() => onApply(snapshot)}>
                  恢复
                </button>
                <button className="button-link" onClick={() => onDelete(snapshot.name)}>
                  删除
                </button>
              </article>
            ))
          )}
        </div>
      </section>
    </div>
  );
}
