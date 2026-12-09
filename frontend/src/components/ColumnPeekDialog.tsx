import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { rows } from "../lib/api";
import { PEEK_LIMIT, peekSummary, peekSummaryLine, peekTitle } from "../lib/columnpeek";

interface Props {
  path: string;
  column: string;
  onClose: () => void;
}

// Read-only sampling view for one column: the backend returns the first rows,
// this dialog only renders them and counts filled cells.
export function ColumnPeekDialog({ path, column, onClose }: Props) {
  const [values, setValues] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(true);

  useEffect(() => {
    let alive = true;
    setBusy(true);
    setError("");
    rows({ path, start: 0, count: PEEK_LIMIT, columns: column })
      .then((response) => {
        if (!alive) return;
        setValues(response.rows.map((row) => row[0] ?? ""));
      })
      .catch((problem: unknown) => {
        if (alive) setError(String(problem));
      })
      .finally(() => {
        if (alive) setBusy(false);
      });
    return () => {
      alive = false;
    };
  }, [path, column]);

  const summary = peekSummary(values);
  const text = values.map((value, index) => `${index + 1}\t${value}`).join("\n");

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog peek" role="dialog" aria-modal="true" aria-labelledby="column-peek-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="column-peek-dialog-title">{peekTitle(column)}</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        {error ? <div className="error">{error}</div> : null}
        {busy ? <p className="hint">正在读取前几行…</p> : null}
        {!busy && !error ? (
          <>
            <p className="hint">{peekSummaryLine(summary)}</p>
            <div className="mini-grid-wrap peek-grid">
              <table className="mini-grid">
                <thead>
                  <tr>
                    <th>#</th>
                    <th>{column}</th>
                  </tr>
                </thead>
                <tbody>
                  {values.map((value, index) => (
                    <tr key={index}>
                      <th>{index + 1}</th>
                      <td>{value === "" ? "(空)" : value}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <div className="report-controls">
              <button className="button-link" onClick={() => void navigator.clipboard?.writeText(text)}>
                复制为两列
              </button>
            </div>
          </>
        ) : null}
      </section>
    </div>
  );
}
