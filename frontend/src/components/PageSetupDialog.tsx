import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import {
  COL_RANGE,
  ROW_RANGE,
  normalizeSetup,
  pageCount,
  pageSummary,
  type PageSetup,
} from "../lib/pagination";

interface Props {
  path: string;
  totalRows: number;
  totalCols: number;
  setup: PageSetup;
  onApply: (setup: PageSetup) => void;
  onClose: () => void;
}

// Page setup as three controls: rows per page, columns per page, and whether the
// dashed page breaks are drawn. The page count updates as you type.
export function PageSetupDialog({ path, totalRows, totalCols, setup, onApply, onClose }: Props) {
  const [draft, setDraft] = useState<PageSetup>(() => normalizeSetup(setup));
  const preview = normalizeSetup(draft);
  const pages = pageCount(totalRows, totalCols, preview);

  const number = (value: string, fallback: number) => {
    const parsed = Number(value);
    return Number.isFinite(parsed) ? parsed : fallback;
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog page-setup-dialog" role="dialog" aria-modal="true" aria-labelledby="page-setup-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="page-setup-dialog-title">分页预览</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <p className="hint">
          {path} · 共 {totalRows.toLocaleString()} 行 × {totalCols} 列 · 当前 {pages.toLocaleString()} 页
        </p>

        <div className="dialog-grid">
          <label>
            每页行数（{ROW_RANGE.min}–{ROW_RANGE.max}）
            <input
              type="number"
              min={ROW_RANGE.min}
              max={ROW_RANGE.max}
              value={draft.rowsPerPage}
              onChange={(event) =>
                setDraft({ ...draft, rowsPerPage: number(event.target.value, draft.rowsPerPage) })
              }
            />
          </label>
          <label>
            每页列数（{COL_RANGE.min}–{COL_RANGE.max}）
            <input
              type="number"
              min={COL_RANGE.min}
              max={COL_RANGE.max}
              value={draft.colsPerPage}
              onChange={(event) =>
                setDraft({ ...draft, colsPerPage: number(event.target.value, draft.colsPerPage) })
              }
            />
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={draft.showLines}
              onChange={(event) => setDraft({ ...draft, showLines: event.target.checked })}
            />
            在表格里显示分页虚线
          </label>
        </div>

        <p className="hint">{pageSummary(totalRows, totalCols, preview)}</p>

        <footer className="dialog-actions">
          <button
            onClick={() => {
              onApply({ ...preview, showLines: false });
            }}
            title="关闭分页线并保留每页行列数"
          >
            隐藏分页线
          </button>
          <button
            onClick={() => {
              // The button promises the lines are shown, whatever the checkbox says.
              onApply({ ...preview, showLines: true });
            }}
          >
            应用并显示分页线
          </button>
          <button className="link-button" onClick={onClose}>
            完成
          </button>
        </footer>
      </section>
    </div>
  );
}
