import { useState } from "react";
import { buildClause, operatorsFor } from "../lib/filters";
import { clausePreview } from "../lib/visual";
import { FILTER_OP_KEY, opForColumn, parseFilterOps, rememberOp } from "../lib/filterop";

interface Props {
  columns: string[];
  kinds: Map<string, string>;
  initialColumn?: string;
  onAdd: (clause: string) => void;
  onClose: () => void;
}

// A column/operator/value form. Nothing here is typed grammar: the user picks a
// column, picks an operator from that column's kind, and fills in a value.
export function FilterDialog({ columns, kinds, initialColumn, onAdd, onClose }: Props) {
  const [column, setColumn] = useState(initialColumn ?? columns[0] ?? "");
  const [op, setOp] = useState(() => {
    const first = initialColumn ?? columns[0] ?? "";
    const allowed = operatorsFor(kinds.get(first)).map((entry) => entry.token);
    return opForColumn(loadOps(), first, allowed);
  });
  const [value, setValue] = useState("");

  function loadOps() {
    try {
      return parseFilterOps(localStorage.getItem(FILTER_OP_KEY));
    } catch {
      return {};
    }
  }

  const persistOp = (forColumn: string, token: string) => {
    try {
      localStorage.setItem(FILTER_OP_KEY, JSON.stringify(rememberOp(loadOps(), forColumn, token)));
    } catch {
      // Memory is optional; filtering still works for this session.
    }
  };

  const ops = operatorsFor(kinds.get(column));
  const selectedOp = ops.find((entry) => entry.token === op) ?? ops[0];
  const needsValue = selectedOp?.needsValue ?? true;
  const clause = buildClause(column, op, value);

  const pickColumn = (next: string) => {
    setColumn(next);
    const allowed = operatorsFor(kinds.get(next)).map((entry) => entry.token);
    setOp(opForColumn(loadOps(), next, allowed));
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>filter rows</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>
        <div className="dialog-grid">
          <label>
            column
            <select value={column} onChange={(event) => pickColumn(event.target.value)}>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                  {kinds.get(entry) ? ` (${kinds.get(entry)})` : ""}
                </option>
              ))}
            </select>
          </label>
          <label>
            condition
            <select
              value={op}
              onChange={(event) => {
                setOp(event.target.value);
                persistOp(column, event.target.value);
              }}
            >
              {ops.map((entry) => (
                <option key={entry.token} value={entry.token}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          {needsValue ? (
            <label>
              value
              <input
                value={value}
                autoFocus
                onChange={(event) => setValue(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" && clause) {
                    onAdd(clause);
                    onClose();
                  }
                }}
                placeholder={kinds.get(column) === "number" ? "e.g. 1000" : "e.g. paris"}
              />
            </label>
          ) : null}
        </div>
        <p className="hint">{selectedOp ? clausePreview(column, selectedOp, value) : ""}</p>
        <footer className="dialog-actions">
          <button
            onClick={() => {
              if (clause) {
                persistOp(column, op);
                onAdd(clause);
                onClose();
              }
            }}
            disabled={!clause}
          >
            add filter
          </button>
        </footer>
      </section>
    </div>
  );
}
