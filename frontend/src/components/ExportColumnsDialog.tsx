import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { columnsParam, normalizePick, pickLabel, pickAll } from "../lib/exportcolumns";
import { exportCaption, filteredExportUrl, type ExportScope } from "../lib/filteredexport";
import { EXPORT_LIMITS, capWarning, exportLimitLabel, normalizeExportLimit } from "../lib/exportlimit";
import { canExport, exportDisabledReason } from "../lib/exportdisable";

interface Props {
 columns: string[];
 scope: ExportScope;
 matched: number | null;
 onClose: () => void;
}

// Pick the columns that leave the app. Links keep the current filter and order.
export function ExportColumnsDialog({ columns, scope, matched, onClose }: Props) {
  const [chosen, setChosen] = useState<string[]>(pickAll(columns).columns);
  const [limit, setLimit] = useState(100_000);
  const param = columnsParam(columns, chosen);
  const picked = normalizePick(columns, chosen);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2>导出列</h2>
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
