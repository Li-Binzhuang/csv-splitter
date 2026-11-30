import { useState } from "react";
import { parseJump } from "../lib/goto";

interface Props {
  total: number;
  columns: string[];
  onClose: () => void;
  onGo: (row: number, col: number | null, shown: number) => void;
}

// Jump-to-row as a dialog: type a row number or a cell address like B42. The
// internal stable keys (`b:` / `v:`) stay inside the API and are never asked for.
export function GoToDialog({ total, columns, onClose, onGo }: Props) {
  const [text, setText] = useState("");
  const [error, setError] = useState("");
  const target = parseJump(text, total, columns.length);

  const go = () => {
    if (!target) {
      setError(total > 0 ? `enter a row between 1 and ${total}, or a cell like A42` : "the sheet has no rows");
      return;
    }
    onGo(target.row, target.col, target.shown);
    onClose();
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>go to</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>
        <div className="dialog-grid">
          <label>
            row or cell
            <input
              value={text}
              placeholder="42 or A42"
              onChange={(event) => {
                setText(event.target.value);
                setError("");
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") go();
              }}
              autoFocus
              size={14}
            />
          </label>
        </div>
        <p className="hint">
          {total > 0 ? `${total.toLocaleString()} data rows` : "no rows"}
          {columns.length > 0 ? ` · ${columns.length} columns` : ""}
        </p>
        {error ? <div className="error">{error}</div> : null}
        <footer className="dialog-actions">
          <button onClick={go} disabled={!target}>
            go
          </button>
        </footer>
      </section>
    </div>
  );
}
