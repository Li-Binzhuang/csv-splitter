import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import {
  MAX_FREEZE_COLS,
  freezeColOptions,
  freezePanePlan,
  freezeRowOptions,
  frozenCounts,
  paneCellFrozen,
  paneSummary,
  type FreezePanePlan,
} from "../lib/frozenpane";

interface Props {
  visibleColumns: string[];
  frozenRows: number;
  frozenColumns: string[];
  onApply: (plan: FreezePanePlan) => void;
  onClose: () => void;
}

// Freeze rows and columns together: pick both counts, see a thumbnail of the
// frozen corner, then apply. Clearing is one button, not a cycle of clicks.
export function FreezePaneDialog({ visibleColumns, frozenRows, frozenColumns, onApply, onClose }: Props) {
  const current = frozenCounts(frozenRows, frozenColumns, visibleColumns);
  const [rows, setRows] = useState(current.rows);
  const [cols, setCols] = useState(current.cols);
  const plan = freezePanePlan(rows, cols, visibleColumns);
  const colOptions = freezeColOptions(visibleColumns);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog freeze-pane-dialog" role="dialog" aria-modal="true" aria-labelledby="freeze-pane-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="freeze-pane-dialog-title">冻结窗格</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <p className="hint">冻结的行留在顶部、冻结的列留在左侧，滚动时一直可见。</p>

        <div className="dialog-grid">
          <label>
            冻结行数
            <select value={rows} onChange={(event) => setRows(Number(event.target.value))}>
              {freezeRowOptions().map((count) => (
                <option key={count} value={count}>
                  {count === 0 ? "不冻结" : `${count} 行`}
                </option>
              ))}
            </select>
          </label>
          <label>
            冻结列数（最多 {MAX_FREEZE_COLS} 列）
            <select value={cols} onChange={(event) => setCols(Number(event.target.value))}>
              {colOptions.map((count) => (
                <option key={count} value={count}>
                  {count === 0 ? "不冻结" : `${count} 列`}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="pane-preview" aria-label="冻结预览">
          {Array.from({ length: 4 }, (_, rowIndex) => (
            <span key={rowIndex} className="pane-preview-row">
              {Array.from({ length: 5 }, (_, colIndex) => (
                <span
                  key={colIndex}
                  className={
                    paneCellFrozen(rowIndex, colIndex, plan.rows, plan.columns.length)
                      ? "pane-preview-cell frozen"
                      : "pane-preview-cell"
                  }
                />
              ))}
            </span>
          ))}
        </div>

        <p className="hint" aria-live="polite">
          {paneSummary(plan.rows, plan.columns.length)}
          {plan.columns.length > 0 ? `：${plan.columns.join("、")}` : ""}
        </p>

        <footer className="dialog-actions">
          <button
            onClick={() => {
              onApply({ rows: 0, columns: [] });
              onClose();
            }}
            disabled={current.rows === 0 && current.cols === 0}
          >
            取消冻结
          </button>
          <button
            onClick={() => {
              onApply(plan);
              onClose();
            }}
          >
            应用冻结
          </button>
          <button className="link-button" onClick={onClose}>
            完成
          </button>
        </footer>
      </section>
    </div>
  );
}
