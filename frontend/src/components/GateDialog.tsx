import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { gate, type GateResponse } from "../lib/api";
import { formatError } from "../lib/errors";
import { busyMessage } from "../lib/loadprogress";
import { gateBrief } from "../lib/validateform";
import { gateFailureText } from "../lib/gatefailures";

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
  const [startedAt, setStartedAt] = useState(0);
  const [tick, setTick] = useState(0);

  useEffect(() => {
    if (!busy) {
      setStartedAt(0);
      return;
    }
    const started = Date.now();
    setStartedAt(started);
    setTick(started);
    const timer = setInterval(() => setTick(Date.now()), 500);
    return () => clearInterval(timer);
  }, [busy]);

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
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="gate-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="gate-dialog-title">发布门禁</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <p className="hint">
          检查这张表够不够发布条件：行数够不够、空值多不多、指定的列有没有重复。不通过只报告问题，不会改动数据。
        </p>

        <div className="dialog-grid">
          <label>
            最少行数
            <input
              value={minRows}
              onChange={(event) => setMinRows(event.target.value)}
              size={8}
            />
          </label>
          <label>
            最多空单元格
            <input
              value={maxEmpty}
              onChange={(event) => setMaxEmpty(event.target.value)}
              size={8}
            />
          </label>
        </div>

        <p className="hint">唯一列</p>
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
              {result.passed ? "校验通过" : "校验未通过"} · {result.rows.toLocaleString()} 行 ·{" "}
              {result.empty.toLocaleString()} 个空值
            </p>
            {result.failures?.length ? (
              <ul className="check-list">
                {result.failures.map((failure, index) => (
                  <li key={index}>{gateFailureText(failure)}</li>
                ))}
              </ul>
            ) : null}
          </div>
        ) : null}

        <footer className="dialog-actions">
          <button onClick={() => void run()} disabled={busy}>
            {busy && startedAt > 0 ? busyMessage("gate", tick - startedAt) : "运行门禁"}
          </button>
        </footer>
      </section>
    </div>
  );
}
