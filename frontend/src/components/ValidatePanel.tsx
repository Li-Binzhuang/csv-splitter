import { useState } from "react";
import { validate, type ValidateResponse } from "../lib/api";
import { parseChecks, summarize } from "../lib/checks";
import { formatError } from "../lib/errors";
import { CollapsibleSection } from "./CollapsibleSection";

interface Props {
  path: string;
}

// Validation lives entirely in `/validate`; this panel only collects the checks
// and renders the report the backend returns.
export function ValidatePanel({ path }: Props) {
  const [checks, setChecks] = useState("name:not-empty");
  const [report, setReport] = useState<ValidateResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = async () => {
    const rules = parseChecks(checks);
    if (rules.length === 0) {
      setError("type at least one check, e.g. name:not-empty");
      return;
    }
    setBusy(true);
    setError("");
    try {
      setReport(await validate(path, rules.join(";")));
    } catch (problem) {
      setReport(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <CollapsibleSection id="validate" title="validation" className="validate-panel">
      <div className="report-controls">
        <input
          value={checks}
          placeholder="checks, e.g. name:not-empty; amount>=0"
          onChange={(event) => setChecks(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") void run();
          }}
          size={34}
        />
        <button onClick={() => void run()} disabled={busy}>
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
    </CollapsibleSection>
  );
}
