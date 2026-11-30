import { useState } from "react";
import {
  RULE_COLORS,
  RULE_OPS,
  addRule,
  removeRule,
  ruleOp,
  type FormatRule,
} from "../lib/conditional";

interface Props {
  columns: string[];
  kinds: Map<string, string>;
  rules: FormatRule[];
  onChange: (rules: FormatRule[]) => void;
  onClose: () => void;
}

// Conditional formatting as a form: column, comparison, value, colour. The list
// of rules is exactly what the grid paints; nothing is sent to the backend.
export function ConditionalFormatDialog({ columns, kinds, rules, onChange, onClose }: Props) {
  const [column, setColumn] = useState(columns[0] ?? "");
  const [op, setOp] = useState(">");
  const [value, setValue] = useState("");
  const [color, setColor] = useState(RULE_COLORS[0]?.value ?? "#ffd6d6");
  const option = ruleOp(op);
  const needsValue = option?.needsValue ?? true;

  const add = () => {
    if (!column) return;
    if (needsValue && value.trim() === "") return;
    const rule: FormatRule = {
      id: `${column}:${op}:${value}:${color}:${rules.length}`,
      column,
      op: op as FormatRule["op"],
      value: needsValue ? value.trim() : "",
      color,
    };
    onChange(addRule(rules, rule));
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>conditional formatting</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>

        <div className="dialog-grid">
          <label>
            column
            <select value={column} onChange={(event) => setColumn(event.target.value)}>
              <option value="">pick a column</option>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                  {kinds.get(entry) ? ` (${kinds.get(entry)})` : ""}
                </option>
              ))}
            </select>
          </label>
          <label>
            when the value is
            <select value={op} onChange={(event) => setOp(event.target.value)}>
              {RULE_OPS.map((entry) => (
                <option key={entry.token} value={entry.token}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          {needsValue ? (
            <label>
              value
              <input
                value={value}
                onChange={(event) => setValue(event.target.value)}
                placeholder={kinds.get(column) === "number" ? "e.g. 1000" : "e.g. paris"}
                size={12}
              />
            </label>
          ) : null}
        </div>

        <div className="swatches">
          {RULE_COLORS.map((entry) => (
            <button
              key={entry.id}
              className={color === entry.value ? "swatch active" : "swatch"}
              style={{ background: entry.value }}
              title={entry.label}
              onClick={() => setColor(entry.value)}
            />
          ))}
          <button onClick={add} disabled={!column || (needsValue && value.trim() === "")}>
            add rule
          </button>
        </div>

        {rules.length > 0 ? (
          <ul className="rule-list">
            {rules.map((rule) => (
              <li key={rule.id}>
                <span className="swatch-dot" style={{ background: rule.color }} />
                <span>
                  {rule.column} {rule.op} {rule.value === "" ? "—" : rule.value}
                </span>
                <button className="link-button" onClick={() => onChange(removeRule(rules, rule.id))}>
                  remove
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="hint">no rules yet — matching cells keep their normal colour.</p>
        )}
        <p className="hint">formatting only paints cells; the stored values never change.</p>
      </section>
    </div>
  );
}
