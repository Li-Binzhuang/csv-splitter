import { useState } from "react";
import { columnsParam, normalizePick, pickLabel, pickAll } from "../lib/exportcolumns";
import { exportCaption, filteredExportUrl, type ExportScope } from "../lib/filteredexport";

interface Props {
 columns: string[];
 scope: ExportScope;
 onClose: () => void;
}

// Pick the columns that leave the app. Links keep the current filter and order.
export function ExportColumnsDialog({ columns, scope, onClose }: Props) {
  const [chosen, setChosen] = useState<string[]>(pickAll(columns).columns);
  const param = columnsParam(columns, chosen);
  const picked = normalizePick(columns, chosen);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>导出列</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>
        <p className="hint">{exportCaption(scope)} · {pickLabel(columns, chosen)}</p>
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
        <div className="report-controls">
          <button onClick={() => setChosen(pickAll(columns).columns)}>全选</button>
          <button onClick={() => setChosen([])}>全不选</button>
          <a className="button-link" href={filteredExportUrl(scope, undefined, param)}>
            导出所选（CSV）
          </a>
          <a className="button-link" href={filteredExportUrl(scope, "xlsx", param)}>
            xlsx
          </a>
          {picked.length === 0 ? <span className="hint">至少选一列才能导出</span> : null}
        </div>
      </section>
    </div>
  );
}
