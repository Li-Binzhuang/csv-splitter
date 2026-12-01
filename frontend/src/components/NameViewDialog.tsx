import { useState } from "react";
import { canSaveName, cleanName, nameHint, NAME_MAX } from "../lib/namedviews";

interface Props {
  current: string;
  existing?: readonly string[];
  onSave: (name: string) => void;
  onClose: () => void;
}

// Save the current filter + sort under a name the user types.
export function NameViewDialog({ current, existing = [], onSave, onClose }: Props) {
  const [name, setName] = useState(current);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>保存命名视图</h2>
          <button className="link-button" onClick={onClose}>
            close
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
        <footer className="dialog-actions">
          <button
            disabled={!canSaveName(name)}
            onClick={() => {
              const clean = cleanName(name);
              if (clean !== "") onSave(clean);
              onClose();
            }}
          >
            save
          </button>
        </footer>
      </section>
    </div>
  );
}
