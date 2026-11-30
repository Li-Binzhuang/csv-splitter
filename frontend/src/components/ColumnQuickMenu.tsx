import { useEffect, useState } from "react";
import { stats } from "../lib/api";
import {
  emptyClause,
  notEmptyClause,
  quickValues,
  valueClause,
  type QuickValue,
} from "../lib/columnmenu";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  column: string;
  x: number;
  y: number;
  onAdd: (clause: string) => void;
  onMore: () => void;
  onClose: () => void;
}

// The header shortcut menu: filter empty, keep only non-empty, or pick one of the
// sampled values. Every item produces the same clause the filter dialog would,
// so nothing here is a second grammar.
export function ColumnQuickMenu({ path, column, x, y, onAdd, onMore, onClose }: Props) {
  const [values, setValues] = useState<QuickValue[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    stats(path, 5_000)
      .then((sampled) => {
        if (!alive) return;
        const found = sampled.columns.find((entry) => entry.name === column);
        setValues(quickValues(found?.top ?? []));
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path, column]);

  useEffect(() => {
    const close = () => onClose();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  const add = (clause: string | null) => {
    if (!clause) return;
    onAdd(clause);
    onClose();
  };

  return (
    <ul
      className="context-menu column-menu"
      style={{ left: x, top: y }}
      onMouseDown={(event) => event.stopPropagation()}
    >
      <li className="menu-note">{column}</li>
      <li>
        <button onClick={() => add(emptyClause(column))}>只显示空值</button>
      </li>
      <li>
        <button onClick={() => add(notEmptyClause(column))}>排除空值</button>
      </li>
      <li>
        <button
          onClick={() => {
            onMore();
            onClose();
          }}
        >
          更多筛选…
        </button>
      </li>
      {values.length > 0 ? <li className="menu-note">常见值（采样）</li> : null}
      {values.map((entry) => (
        <li key={entry.value}>
          <button onClick={() => add(valueClause(column, entry.value))}>
            {entry.value} <span className="hint">×{entry.count}</span>
          </button>
        </li>
      ))}
      {error ? <li className="menu-note">{error}</li> : null}
    </ul>
  );
}
