import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import {
  RULES,
  addCheck,
  buildCheck,
  describeCheck,
  removeCheck,
} from "../lib/validateform";

interface Props {
  columns: string[];
  rules: string[];
  onSave: (rules: string[]) => void;
  onClose: () => void;
}

// Saved per-sheet validation rules used to warn while editing. The backend
// /validate still owns the authoritative report; these are edit-time hints.
export function CellRulesDialog({ columns, rules, onSave, onClose }: Props) {
  const [draft, setDraft] = useState<string[]>(rules);
  const [column, setColumn] = useState(columns[0] ?? "");
  const [rule, setRule] = useState(RULES[0]?.id ?? "not-empty");
  const [value, setValue] = useState("");
  const option = RULES.find((entry) => entry.id === rule);
  const check = buildCheck(column, rule, value);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog cellrules-dialog" role="dialog" aria-modal="true" aria-labelledby="cell-rules-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="cell-rules-dialog-title">校验规则</h2>
        <p className="hint">编辑单元格时按这些规则提示；保存后本表沿用，后端校验仍以「数据校验…」为准。</p>
        <div className="dialog-grid">
          <label>
            列
            <select value={column} onChange={(event) => setColumn(event.target.value)}>
              {columns.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label>
            规则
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
              值
              <input value={value} onChange={(event) => setValue(event.target.value)} />
            </label>
          ) : null}
          <button onClick={() => check && setDraft(addCheck(draft, check))} disabled={!check}>
            添加规则
          </button>
        </div>
        {draft.length === 0 ? (
          <p className="hint">还没有规则。</p>
        ) : (
          <ul className="rule-list">
            {draft.map((entry) => (
              <li key={entry}>
                <span>{describeCheck(entry)}</span>
                <button className="link-button" onClick={() => setDraft(removeCheck(draft, entry))}>
                  删除
                </button>
              </li>
            ))}
          </ul>
        )}
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button
            className="primary"
            onClick={() => {
              onSave(draft);
              onClose();
            }}
          >
            保存规则
          </button>
        </div>
      </section>
    </div>
  );
}
