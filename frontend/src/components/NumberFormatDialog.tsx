import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import {
  NUMBER_STYLES,
  ruleFor,
  setRule,
  styleOption,
  type NumberRule,
} from "../lib/numberformat";

interface Props {
  columns: string[];
  kinds: Map<string, string>;
  rules: NumberRule[];
  onChange: (rules: NumberRule[]) => void;
  onClose: () => void;
}

// Column number formats as a form: pick a column, a style and (when the style
// uses them) decimals. Only the display changes.
export function NumberFormatDialog({ columns, kinds, rules, onChange, onClose }: Props) {
  const [column, setColumn] = useState(columns[0] ?? "");
  const [style, setStyle] = useState("thousands");
  const [decimals, setDecimals] = useState("2");
  const option = styleOption(style);
  const current = ruleFor(rules, column);

  const apply = () => {
    if (!column) return;
    onChange(
      setRule(rules, {
        column,
        style: style as NumberRule["style"],
        decimals: option?.needsDecimals ? Number(decimals) : 0,
      }),
    );
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="number-format-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="number-format-dialog-title">数字格式</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <div className="dialog-grid">
          <label>
            列
            <select value={column} onChange={(event) => setColumn(event.target.value)}>
              <option value="">选择列</option>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                  {kinds.get(entry) ? ` (${kinds.get(entry)})` : ""}
                </option>
              ))}
            </select>
          </label>
          <label>
            格式
            <select value={style} onChange={(event) => setStyle(event.target.value)}>
              {NUMBER_STYLES.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          {option?.needsDecimals ? (
            <label>
              小数位
              <input
                value={decimals}
                onChange={(event) => setDecimals(event.target.value)}
                size={4}
              />
            </label>
          ) : null}
        </div>

        <p className="hint">
          {current
            ? `${current.column} currently uses ${styleOption(current.style)?.label ?? current.style}`
            : "no format yet; cells show the backend text verbatim"}
        </p>
        <p className="hint">display only — the stored value and edits keep their original text.</p>

        <div className="dialog-actions">
          <button onClick={apply} disabled={!column}>
            应用到此列
          </button>
          {current ? (
            <button
              className="link-button"
              onClick={() => onChange(setRule(rules, { column, style: "plain", decimals: 0 }))}
            >
              清除此列格式
            </button>
          ) : null}
        </div>

        {rules.length > 0 ? (
          <ul className="rule-list">
            {rules.map((rule) => (
              <li key={rule.column}>
                <span>
                  {rule.column} · {styleOption(rule.style)?.label ?? rule.style}
                  {styleOption(rule.style)?.needsDecimals ? ` · ${rule.decimals}` : ""}
                </span>
                <button
                  className="link-button"
                  onClick={() => onChange(setRule(rules, { column: rule.column, style: "plain", decimals: 0 }))}
                >
                  移除
                </button>
              </li>
            ))}
          </ul>
        ) : null}
      </section>
    </div>
  );
}
