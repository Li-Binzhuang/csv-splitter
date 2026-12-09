import { DialogKeys } from "./DialogKeys";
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
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="alias-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="alias-dialog-title">列别名 · {column}</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <input
          value={alias}
          maxLength={ALIAS_MAX}
          placeholder="表头显示的别名（留空＝用真名）"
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
            保存别名
          </button>
        </footer>
      </section>
    </div>
  );
}
