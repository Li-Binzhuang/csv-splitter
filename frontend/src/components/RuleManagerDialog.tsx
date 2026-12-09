import { useState } from "react";
import { DialogKeys } from "./DialogKeys";
import { dangerPrompt } from "../lib/danger";
import type { FormatRule } from "../lib/conditional";
import { dropRule, ruleRows, rulesSummary } from "../lib/rulemanager";

interface Props {
  path: string;
  rules: FormatRule[];
  onChange: (rules: FormatRule[]) => void;
  onClose: () => void;
}

// Every conditional-format rule on this sheet in one table: what it matches, in
// words, and one button to drop it. Adding a rule stays in 条件格式…
export function RuleManagerDialog({ path, rules, onChange, onClose }: Props) {
  const rows = ruleRows(rules);
  // Clearing every rule at once is the one action here that cannot be undone by hand.
  const [confirmClear, setConfirmClear] = useState(false);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog rule-manager-dialog" role="dialog" aria-modal="true" aria-labelledby="rule-manager-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="rule-manager-dialog-title">条件格式管理器</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <p className="hint">
          {rulesSummary(rules)} · {path}
        </p>

        {rows.length === 0 ? (
          <p className="hint">还没有规则；到「格式 → 条件格式…」里按列、条件、颜色添加即可。</p>
        ) : (
          <table className="rule-manager-table">
            <thead>
              <tr>
                <th>#</th>
                <th>列</th>
                <th>条件</th>
                <th>颜色</th>
                <th>操作</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row, index) => (
                <tr key={row.id} data-rule-row={row.id}>
                  <td>{index + 1}</td>
                  <td>{row.column}</td>
                  <td title={row.summary}>
                    {row.condition}
                    {row.value === "" ? "" : ` ${row.value}`}
                  </td>
                  <td>
                    <span className="rule-swatch" style={{ background: row.color }} aria-hidden />
                    {row.colorName}
                  </td>
                  <td>
                    <button className="link-button" onClick={() => onChange(dropRule(rules, row.id))}>
                      删除
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}

        <footer className="dialog-actions">
          {confirmClear && rules.length > 0 ? (
            <>
              <span className="danger-question">{dangerPrompt("clear-rules", rules.length).question}</span>
              <button
                className="danger"
                onClick={() => {
                  onChange([]);
                  setConfirmClear(false);
                }}
              >
                {dangerPrompt("clear-rules", rules.length).confirm}
              </button>
              <button className="link-button" onClick={() => setConfirmClear(false)}>
                取消
              </button>
            </>
          ) : (
            <button
              onClick={() => setConfirmClear(true)}
              disabled={rules.length === 0}
              title="删除这张表上的全部条件格式规则"
            >
              全部清除
            </button>
          )}
          <button className="link-button" onClick={onClose}>
            完成
          </button>
        </footer>
      </section>
    </div>
  );
}
