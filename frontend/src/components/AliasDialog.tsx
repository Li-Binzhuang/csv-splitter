import { useState } from "react";
import { ALIAS_MAX, cleanAlias } from "../lib/colalias";

interface Props {
  column: string;
  value: string;
  onSave: (alias: string) => void;
  onClose: () => void;
}

// Display-only rename of a column header.
export function AliasDialog({ column, value, onSave, onClose }: Props) {
  const [alias, setAlias] = useState(value);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>列别名 · {column}</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>
        <input
          value={alias}
          maxLength={ALIAS_MAX}
          placeholder="business name for the header (blank = real name)"
          onChange={(event) => setAlias(event.target.value)}
          size={28}
        />
        <p className="hint">只改列头显示；筛选、排序、导出仍按原名 {column}。</p>
        <footer className="dialog-actions">
          <button
            onClick={() => {
              onSave(cleanAlias(alias));
              onClose();
            }}
          >
            save alias
          </button>
        </footer>
      </section>
    </div>
  );
}
