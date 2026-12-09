import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { freezePrefix } from "../lib/frozenstore";

interface Props {
  columns: string[];
  initial: string[];
  onApply: (columns: string[]) => void;
  onClose: () => void;
}

// Freeze the leading N columns. The pinned prefix stays visible while the rest
// scrolls; zero clears the freeze.
export function FreezeDialog({ columns, initial, onApply, onClose }: Props) {
  const [count, setCount] = useState(Math.min(initial.length, columns.length));
  const names = freezePrefix(columns, count);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog freeze-dialog" role="dialog" aria-modal="true" aria-labelledby="freeze-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="freeze-dialog-title">冻结列</h2>
        <p className="hint">冻结前 N 列：它们固定可见，其余列横向滚动。</p>
        <label>
          冻结前
          <select value={count} onChange={(event) => setCount(Number(event.target.value))}>
            {Array.from({ length: Math.min(6, columns.length + 1) }, (_, index) => (
              <option key={index} value={index}>
                {index === 0 ? "不冻结" : `${index} 列`}
              </option>
            ))}
          </select>
        </label>
        <p className="hint">{names.length > 0 ? names.join(" · ") : "当前不冻结任何列"}</p>
        <div className="freeze-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" onClick={() => onApply(names)}>
            应用
          </button>
        </div>
      </section>
    </div>
  );
}
