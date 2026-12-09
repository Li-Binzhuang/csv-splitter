import { DialogKeys } from "./DialogKeys";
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
      setError("至少加一条规则");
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
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="validate-form-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="validate-form-dialog-title">数据校验</h2>
          <button className="link-button" onClick={onClose}>
            关闭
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
            添加规则
          </button>
          <label>
            检查前多少行（可留空 = 全表）
            <input
              value={limit}
              onChange={(event) => setLimit(event.target.value)}
              placeholder="例如：200"
              size={8}
            />
          </label>
        </div>

        <ul className="check-list">
          {checks.map((entry) => (
            <li key={entry}>
              <span>{entry}</span>
              <button className="link-button" onClick={() => setChecks(removeCheck(checks, entry))}>
                移除
              </button>
            </li>
          ))}
          {checks.length === 0 ? <li className="hint">还没有规则</li> : null}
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
                    <code>{violation.value || "（空）"}</code>
                  </li>
                ))}
              </ul>
            ) : null}
          </div>
        ) : null}

        <footer className="dialog-actions">
          <button onClick={() => void run()} disabled={busy || checks.length === 0}>
            开始检查
          </button>
        </footer>
      </section>
    </div>
  );
}
