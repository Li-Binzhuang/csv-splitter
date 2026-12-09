import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { canSaveName, cleanName, nameHint, NAME_MAX } from "../lib/namedviews";
import { overwriteItemCount, overwriteViewPrompt } from "../lib/viewdelete";

interface Props {
  current: string;
  suggested?: string;
  existing?: readonly string[];
  onSave: (name: string) => void;
  onClose: () => void;
}

// Save the current filter + sort under a name the user types. A duplicate name
// asks for overwrite confirmation before replacing the saved view.
export function NameViewDialog({ current, suggested = "", existing = [], onSave, onClose }: Props) {
  const [name, setName] = useState(current || suggested);
  const [confirming, setConfirming] = useState(false);
  const clean = cleanName(name);
  const duplicate = existing.includes(clean);

  if (confirming) {
    return (
      <div className="dialog-backdrop" onClick={onClose}>
        <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="name-view-dialog-title" onClick={(event) => event.stopPropagation()}>
          <DialogKeys onClose={onClose} />
          <h2 id="name-view-dialog-title">覆盖命名视图</h2>
          <p className="hint">{overwriteViewPrompt(clean)}</p>
          <p className="hint">确认项：{overwriteItemCount()}</p>
          <div className="clean-actions">
            <button onClick={() => setConfirming(false)}>返回</button>
            <button
              className="primary"
              onClick={() => {
                onSave(clean);
                onClose();
              }}
            >
              仍要覆盖
            </button>
          </div>
        </section>
      </div>
    );
  }

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2>保存命名视图</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <input
          value={name}
          maxLength={NAME_MAX}
          placeholder="例如 只看 Puebla 大额"
          onChange={(event) => setName(event.target.value)}
          size={26}
        />
        <p className="hint">{nameHint(name, existing)}</p>
        <p className="hint">保存当前筛选与排序；同名视图会被覆盖。</p>
        {duplicate ? (
          <p className="hint">同名保存将先要求确认覆盖。</p>
        ) : null}
        <footer className="dialog-actions">
          <button
            disabled={!canSaveName(name)}
            onClick={() => {
              if (duplicate) {
                setConfirming(true);
                return;
              }
              onSave(clean);
              onClose();
            }}
          >
            保存
          </button>
        </footer>
      </section>
    </div>
  );
}
