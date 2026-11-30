import { useEffect, useState } from "react";
import { schema, validate, type ValidateResponse } from "../lib/api";
import { parseChecks, summarize } from "../lib/checks";
import { formatError } from "../lib/errors";
import {
  RULES,
  addCheck,
  buildCheck,
  checksText,
  describeCheck,
  removeCheck,
} from "../lib/validateform";
import { CollapsibleSection } from "./CollapsibleSection";

interface Props {
  path: string;
}

// Validation rules are assembled from dropdowns (column + rule + value); the list
// shows them as human labels. The raw `checks` wire text is reachable only through
// the closed "advanced" fold, so a normal user never types a rule.
export function ValidatePanel({ path }: Props) {
  const [columns, setColumns] = useState<string[]>([]);
  const [checks, setChecks] = useState<string[]>([]);
  const [column, setColumn] = useState("");
  const [rule, setRule] = useState(RULES[0]?.id ?? "not-empty");
  const [value, setValue] = useState("");
  const [advanced, setAdvanced] = useState(false);
  const [advancedText, setAdvancedText] = useState("");
  const [report, setReport] = useState<ValidateResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    schema(path)
      .then((sheet) => {
        if (!alive) return;
        const names = sheet.columns.map((column) => column.name);
        setColumns(names);
        setColumn((current) => current || names[0] || "");
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [path]);

  const option = RULES.find((entry) => entry.id === rule);
  const preview = buildCheck(column, rule, value);
  const describe = (check: string) => describeCheck(check);

  const add = () => {
    if (!column) {
      setError("pick a column first");
      return;
    }
    const wire = buildCheck(column, rule, value);
    if (!wire) {
      setError("this rule needs a value");
      return;
    }
    setError("");
    setChecks((current) => addCheck(current, wire));
  };

  const run = async () => {
    if (checks.length === 0) {
      setError("add at least one rule");
      return;
    }
    setBusy(true);
    setError("");
    try {
      setReport(await validate(path, checksText(checks)));
    } catch (problem) {
      setReport(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <CollapsibleSection id="validate" title="validation" className="validate-panel">
      <div className="dialog-grid">
        <label>
          column
          <select value={column} onChange={(event) => setColumn(event.target.value)}>
            <option value="">pick a column</option>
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
            <input value={value} onChange={(event) => setValue(event.target.value)} size={10} />
          </label>
        ) : null}
      </div>
      <div className="report-controls">
        <span className="hint">{preview || "pick a column and rule to preview"}</span>
        <button onClick={add} disabled={!column}>
          add rule
        </button>
      </div>

      {checks.length > 0 ? (
        <ul className="check-list">
          {checks.map((check) => (
            <li key={check}>
              <span>{describe(check)}</span>
              <button className="link-button" onClick={() => setChecks(removeCheck(checks, check))}>
                remove
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="hint">no rules yet — add one above</p>
      )}

      <div className="report-controls">
        <button onClick={() => void run()} disabled={busy || checks.length === 0}>
          validate
        </button>
        {report ? (
          <span className={report.ok ? "status ok" : "status"}>
            {summarize(report)}
            {report.truncated ? " · truncated" : ""}
          </span>
        ) : null}
      </div>
      {error ? <div className="error">{error}</div> : null}
      {report && report.violations.length > 0 ? (
        <ul className="violations">
          {report.violations.slice(0, 20).map((violation) => (
            <li key={`${violation.row}-${violation.column}-${violation.rule}`}>
              row {violation.row} · {violation.column} · {violation.rule} ·{" "}
              {violation.value === "" ? "(empty)" : violation.value}
            </li>
          ))}
          {report.violations.length > 20 ? (
            <li className="hint">…and {report.violations.length - 20} more</li>
          ) : null}
        </ul>
      ) : null}

      <details
        className="advanced-fold"
        open={advanced}
        onToggle={(event) => setAdvanced((event.target as HTMLDetailsElement).open)}
      >
        <summary>advanced: edit the rule text</summary>
        <textarea
          value={advancedText}
          placeholder="add rules with the form above; this fold is for power users"
          onChange={(event) => setAdvancedText(event.target.value)}
          rows={3}
        />
        <div className="report-controls">
          <button
            onClick={() => {
              setChecks(parseChecks(advancedText));
              setAdvancedText("");
            }}
          >
            use this list
          </button>
          <button onClick={() => setAdvancedText(checksText(checks))}>load current rules</button>
        </div>
      </details>
    </CollapsibleSection>
  );
}
