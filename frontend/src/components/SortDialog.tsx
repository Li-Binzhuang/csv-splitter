import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { sortDirLabel, sortKeysFrom, sortOrder, sortSummary, withSortKey, withoutSortKey, type SortDir } from "../lib/visual";

interface Props {
  columns: string[];
  order: string;
  onApply: (order: string) => void;
  onClose: () => void;
}

// Multi-key sorting without an expression: pick a column, pick asc/desc, add it
// to the list; the backend receives the same `order` string it always did.
export function SortDialog({ columns, order, onApply, onClose }: Props) {
  const [keys, setKeys] = useState(() => sortKeysFrom(order));
  const [column, setColumn] = useState(columns[0] ?? "");
  const [dir, setDir] = useState<SortDir>("asc");

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="sort-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="sort-dialog-title">排序</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <div className="dialog-grid">
          <label>
            列
            <select value={column} onChange={(event) => setColumn(event.target.value)}>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
          <label>
            方向
            <select value={dir} onChange={(event) => setDir(event.target.value as SortDir)}>
              <option value="asc">升序</option>
              <option value="desc">降序</option>
            </select>
          </label>
          <button
            onClick={() => setKeys(withSortKey(keys, { column, dir }))}
            disabled={!column}
          >
            添加排序键
          </button>
        </div>
        {keys.length > 0 ? (
          <ul className="sort-keys">
            {keys.map((key, index) => (
              <li key={key.column}>
                <span>
                  {index + 1}. {key.column} {sortDirLabel(key.dir)}
                </span>
                <button className="link-button" onClick={() => setKeys(withoutSortKey(keys, key.column))}>
                  移除
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="hint">还没有排序键。想快速排一列，直接点列头；要按多列排，就一列一列加进来。</p>
        )}
        <p className="hint">当前：{sortSummary(keys)}</p>
        <footer className="dialog-actions">
          <button
            onClick={() => {
              onApply(sortOrder(keys));
              onClose();
            }}
          >
            应用排序
          </button>
          <button
            className="link-button"
            onClick={() => {
              setKeys([]);
              onApply("");
              onClose();
            }}
          >
            清除排序
          </button>
        </footer>
      </section>
    </div>
  );
}
