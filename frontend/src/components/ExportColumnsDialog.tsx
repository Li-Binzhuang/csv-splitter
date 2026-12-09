import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { columnsParam, normalizePick, pickLabel, pickAll } from "../lib/exportcolumns";
import { exportCaption, filteredExportUrl, type ExportScope } from "../lib/filteredexport";
import { EXPORT_LIMITS, capWarning, exportLimitLabel, normalizeExportLimit } from "../lib/exportlimit";
import { canExport, exportDisabledReason } from "../lib/exportdisable";
import { exportByteNote } from "../lib/exportbytes";

interface Props {
 columns: string[];
 scope: ExportScope;
 matched: number | null;
 /** Rows in the sheet when the count is exact; null when it is only a lower bound. */
 total: number | null;
 /** Applied journalled edits, so the note can say which bytes these are. */
 edits: number;
 onClose: () => void;
 /** Opens the existing 分卷导出 dialog with the columns picked here; offered only when the cap really cuts. */
 onOpenParts: (picked: string[]) => void;
}

// Pick the columns that leave the app. Links keep the current filter and order.
export function ExportColumnsDialog({ columns, scope, matched, total, edits, onClose, onOpenParts }: Props) {
  const [chosen, setChosen] = useState<string[]>(pickAll(columns).columns);
  const [limit, setLimit] = useState(100_000);
  const param = columnsParam(columns, chosen);
  const picked = normalizePick(columns, chosen);
  const rowsKnown = matched ?? total;
  // The sentence says "incomplete"; this is the way out of that state.
  const capped = limit > 0 && (rowsKnown === null || rowsKnown > limit);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="export-columns-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="export-columns-dialog-title">导出列</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <p className="hint">
          {exportCaption(scope, limit)} · {pickLabel(columns, chosen)}
        </p>
        <label className="hint">
          行数上限
          <select value={limit} onChange={(event) => setLimit(normalizeExportLimit(event.target.value))}>
            {EXPORT_LIMITS.map((option) => (
              <option key={option} value={option}>
                {exportLimitLabel(option)}
              </option>
            ))}
          </select>
        </label>
        <div className="check-list">
          {columns.map((column) => (
            <label key={column} className="check-row">
              <input
                type="checkbox"
                checked={chosen.includes(column)}
                onChange={(event) => {
                  const next = event.target.checked
                    ? [...chosen, column]
                    : chosen.filter((entry) => entry !== column);
                  setChosen(normalizePick(columns, next));
                }}
              />
              {column}
            </label>
          ))}
        </div>
        {capWarning(matched, limit) ? <p className="hint warning">{capWarning(matched, limit)}</p> : null}
        {/* Picking columns already rebuilds the rows; say it here instead of after the download. */}
        <p className="hint">
          {exportByteNote({ edits, columns: param, limit, total: rowsKnown })}
          {capped ? (
            <>
              {" "}
              <button className="link-button" onClick={() => onOpenParts(picked)}>
                分卷导出全部…
              </button>
            </>
          ) : null}
        </p>
        <div className="report-controls">
          <button onClick={() => setChosen(pickAll(columns).columns)}>全选</button>
          <button onClick={() => setChosen([])}>全不选</button>
          {canExport(picked) ? (
            <>
              <a className="button-link" href={filteredExportUrl(scope, undefined, param, limit)}>
                导出所选（CSV）
              </a>
              <a className="button-link" href={filteredExportUrl(scope, "xlsx", param, limit)}>
                xlsx
              </a>
              <a className="button-link" href={filteredExportUrl(scope, "json", param, limit)}>
                JSON
              </a>
              <a className="button-link" href={filteredExportUrl(scope, "ndjson", param, limit)}>
                NDJSON
              </a>
            </>
          ) : (
            <span className="hint export-disabled" aria-disabled="true">
              {exportDisabledReason(columns, picked)}
            </span>
          )}
        </div>
      </section>
    </div>
  );
}
