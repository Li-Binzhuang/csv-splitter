import { useState } from "react";
import { sortKeysFrom, sortOrder, sortSummary, withSortKey, withoutSortKey, type SortDir } from "../lib/visual";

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
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>sort</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>
        <div className="dialog-grid">
          <label>
            column
            <select value={column} onChange={(event) => setColumn(event.target.value)}>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          </label>
          <label>
            direction
            <select value={dir} onChange={(event) => setDir(event.target.value as SortDir)}>
              <option value="asc">ascending</option>
              <option value="desc">descending</option>
            </select>
          </label>
          <button
            onClick={() => setKeys(withSortKey(keys, { column, dir }))}
            disabled={!column}
          >
            add key
          </button>
        </div>
        {keys.length > 0 ? (
          <ul className="sort-keys">
            {keys.map((key, index) => (
              <li key={key.column}>
                <span>
                  {index + 1}. {key.column} {key.dir}
                </span>
                <button className="link-button" onClick={() => setKeys(withoutSortKey(keys, key.column))}>
                  remove
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="hint">no sort keys yet — click a column header for a quick sort</p>
        )}
        <p className="hint">current: {sortSummary(keys)}</p>
        <footer className="dialog-actions">
          <button
            onClick={() => {
              onApply(sortOrder(keys));
              onClose();
            }}
          >
            apply sort
          </button>
          <button
            className="link-button"
            onClick={() => {
              setKeys([]);
              onApply("");
              onClose();
            }}
          >
            clear sort
          </button>
        </footer>
      </section>
    </div>
  );
}
