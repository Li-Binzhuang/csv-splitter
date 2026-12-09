import { DialogKeys } from "./DialogKeys";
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
      setError(total > 0 ? `请输入 1 到 ${total} 之间的行号，或像 A42 这样的单元格` : "这张表没有数据行");
      return;
    }
    onGo(target.row, target.col, target.shown);
    onClose();
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="go-to-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="go-to-dialog-title">跳转到</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <div className="dialog-grid">
          <label>
            行号或单元格
            <input
              value={text}
              placeholder="42 或 A42"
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
          {total > 0 ? `共 ${total.toLocaleString()} 行数据` : "没有数据行"}
          {columns.length > 0 ? ` · ${columns.length} columns` : ""}
        </p>
        {error ? <div className="error">{error}</div> : null}
        <footer className="dialog-actions">
          <button onClick={go} disabled={!target}>
            跳转
          </button>
        </footer>
      </section>
    </div>
  );
}
