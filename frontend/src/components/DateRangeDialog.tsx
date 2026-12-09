import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { dateColumns, dateRangeClauses, rangeHint, type DateColumn } from "../lib/daterange";

interface Props {
  columns: DateColumn[];
  onApply: (clauses: string[]) => void;
  onClose: () => void;
}

// Pick a date-like column and two dates; the clauses are ordinary `>=`/`<=`
// filters the backend evaluates, so the grid needs no date parsing.
export function DateRangeDialog({ columns, onApply, onClose }: Props) {
  const options = dateColumns(columns);
  const [column, setColumn] = useState(options[0] ?? "");
  const [start, setStart] = useState("");
  const [end, setEnd] = useState("");
  const clauses = dateRangeClauses(column, start, end);
  const valid = clauses.length > 0;

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog date-range-dialog" role="dialog" aria-modal="true" aria-labelledby="date-range-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="date-range-dialog-title">日期范围筛选</h2>
        {options.length === 0 ? (
          <p className="hint">这张表没有识别出日期列；可先在「列类型」里把列标为日期。</p>
        ) : (
          <>
            <label>
              日期列
              <select value={column} onChange={(event) => setColumn(event.target.value)}>
                {options.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            <div className="dialog-grid">
              <label>
                起始日期
                <input type="date" value={start} onChange={(event) => setStart(event.target.value)} />
              </label>
              <label>
                结束日期
                <input type="date" value={end} onChange={(event) => setEnd(event.target.value)} />
              </label>
            </div>
            <p className="hint">{rangeHint(start, end)}</p>
            <p className="hint">{clauses.length > 0 ? clauses.join(" 且 ") : "两个日期都为空时不会应用筛选"}</p>
          </>
        )}
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" disabled={!valid} onClick={() => onApply(clauses)}>
            应用筛选
          </button>
        </div>
      </section>
    </div>
  );
}
