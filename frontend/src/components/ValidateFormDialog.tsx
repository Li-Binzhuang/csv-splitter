import { useState } from "react";
import { validate, type ValidateResponse } from "../lib/api";
import { formatError } from "../lib/errors";
import { summarize } from "../lib/checks";
import {
  RULES,
  addCheck,
  buildCheck,
  checksText,
  removeCheck,
} from "../lib/validateform";

interface Props {
  path: string;
  columns: string[];
  onClose: () => void;
}

// Validation as a form: column select + rule select + optional value. The list of
// checks becomes the `checks` parameter; the backend returns the report.
export function ValidateFormDialog({ path, columns, onClose }: Props) {
  const [checks, setChecks] = useState<string[]>([]);
  const [column, setColumn] = useState(columns[0] ?? "");
  const [rule, setRule] = useState(RULES[0]?.id ?? "not-empty");
  const [value, setValue] = useState("");
  const [limit, setLimit] = useState("");
  const [report, setReport] = useState<ValidateResponse | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const option = RULES.find((entry) => entry.id === rule);
  const check = buildCheck(column, rule, value);

  const run = async () => {
    if (checks.length === 0) {
      setError("add at least one rule");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const response = await validate(
        path,
        checksText(checks),
        limit === "" ? undefined : Number(limit),
      );
      setReport(response);
    } catch (problem) {
      setReport(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>check the data</h2>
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
            rule
            <select value={rule} onChange={(event) => setRule(event.target.value)}>
              {RULES.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          {option?.needsValue ? (
            <label>
              value
              <input value={value} onChange={(event) => setValue(event.target.value)} />
            </label>
          ) : null}
          <button
            onClick={() => check && setChecks(addCheck(checks, check))}
            disabled={!check}
          >
            add rule
          </button>
          <label>
            limit rows (optional)
            <input
              value={limit}
              onChange={(event) => setLimit(event.target.value)}
              placeholder="e.g. 200"
              size={8}
            />
          </label>
        </div>

        <ul className="check-list">
          {checks.map((entry) => (
            <li key={entry}>
              <span>{entry}</span>
              <button className="link-button" onClick={() => setChecks(removeCheck(checks, entry))}>
                remove
              </button>
            </li>
          ))}
          {checks.length === 0 ? <li className="hint">no rules yet</li> : null}
        </ul>

        {error ? <div className="error">{error}</div> : null}
        {report ? (
          <div className="check-report">
            <p className="matched">{summarize(report)}</p>
            {report.violations.length > 0 ? (
              <ul className="check-list">
                {report.violations.slice(0, 20).map((violation, index) => (
                  <li key={index}>
                    row {violation.row} · {violation.column} · {violation.rule} ·{" "}
                    <code>{violation.value || "(empty)"}</code>
                  </li>
                ))}
              </ul>
            ) : null}
          </div>
        ) : null}

        <footer className="dialog-actions">
          <button onClick={() => void run()} disabled={busy || checks.length === 0}>
            run checks
          </button>
        </footer>
      </section>
    </div>
  );
}
