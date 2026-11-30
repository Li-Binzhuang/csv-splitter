import { useState } from "react";
import { cellAddress } from "../lib/grid";

interface Props {
  row: number;
  col: number;
  value: string;
  onSave: (text: string) => void;
  onClose: () => void;
}

// A note is browser-local: it never becomes a journal operation.
export function CommentDialog({ row, col, value, onSave, onClose }: Props) {
  const [text, setText] = useState(value);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>note · {cellAddress(row, col)}</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>
        <textarea
          className="comment-box"
          value={text}
          placeholder="a reminder for this cell (kept in this browser only)"
          onChange={(event) => setText(event.target.value)}
          rows={4}
        />
        <p className="hint">notes are not written to the sheet or its journal; clearing the text removes it.</p>
        <footer className="dialog-actions">
          <button
            onClick={() => {
              onSave(text);
              onClose();
            }}
          >
            save note
          </button>
        </footer>
      </section>
    </div>
  );
}
