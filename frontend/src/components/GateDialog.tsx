import { useState } from "react";
import { gate, type GateResponse } from "../lib/api";
import { formatError } from "../lib/errors";
import { gateBrief } from "../lib/validateform";

interface Props {
  path: string;
  columns: string[];
  onClose: () => void;
}

// Release gate as a form: minimum rows, maximum empty cells, unique columns.
export function GateDialog({ path, columns, onClose }: Props) {
  const [minRows, setMinRows] = useState("100");
  const [maxEmpty, setMaxEmpty] = useState("0");
  const [unique, setUnique] = useState<string[]>([]);
  const [result, setResult] = useState<GateResponse | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const toggleUnique = (column: string) => {
    setUnique((current) =>
      current.includes(column)
        ? current.filter((entry) => entry !== column)
        : [...current, column],
    );
  };

  const run = async () => {
    setBusy(true);
    setError("");
    try {
      const response = await gate({
        path,
        minRows: minRows === "" ? undefined : Number(minRows),
        maxEmpty: maxEmpty === "" ? undefined : Number(maxEmpty),
        unique: unique.length === 0 ? undefined : unique.join(","),
      });
      setResult(response);
    } catch (problem) {
      setResult(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>release gate</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>

        <div className="dialog-grid">
          <label>
            minimum rows
            <input
              value={minRows}
              onChange={(event) => setMinRows(event.target.value)}
              size={8}
            />
          </label>
          <label>
            maximum empty cells
            <input
              value={maxEmpty}
              onChange={(event) => setMaxEmpty(event.target.value)}
              size={8}
            />
          </label>
        </div>

        <p className="hint">unique columns</p>
        <div className="clause-chips">
          {columns.map((column) => (
            <button
              key={column}
              className={unique.includes(column) ? "chip active" : "chip"}
              onClick={() => toggleUnique(column)}
            >
              {column}
            </button>
          ))}
        </div>

        <p className="hint">{gateBrief(minRows, maxEmpty, unique)}</p>
        {error ? <div className="error">{error}</div> : null}

        {result ? (
          <div className="check-report">
            <p className={result.passed ? "matched ok" : "error"}>
              {result.passed ? "gate passed" : "gate failed"} · rows {result.rows} · empty{" "}
              {result.empty}
            </p>
            {result.failures?.length ? (
              <ul className="check-list">
                {result.failures.map((failure, index) => (
                  <li key={index}>{failure}</li>
                ))}
              </ul>
            ) : null}
          </div>
        ) : null}

        <footer className="dialog-actions">
          <button onClick={() => void run()} disabled={busy}>
            run gate
          </button>
        </footer>
      </section>
    </div>
  );
}
