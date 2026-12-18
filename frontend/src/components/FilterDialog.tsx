import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { kindLabel } from "../lib/coltype";
import { buildClause, operatorsFor } from "../lib/filters";
import {
  selectAllValues,
  toggleValue,
  valuePickLabel,
  valuePreview,
  valueSourceLabel,
  type ValueOption,
  type ValueSource,
} from "../lib/valuefilter";
import { clausePreview } from "../lib/visual";
import { FILTER_OP_KEY, opForColumn, parseFilterOps, rememberOp } from "../lib/filterop";

interface Props {
  columns: string[];
  kinds: Map<string, string>;
  initialColumn?: string;
  /** Loads the selected column's top values; the dialog calls it per column. */
  loadValues?: (column: string) => Promise<ValueSource>;
  onAdd: (clause: string) => void;
  /** Apply the checked values as one list clause (plus `empty` when picked). */
  onAddValues?: (values: string[], column: string) => void;
  onClose: () => void;
}

// A column/operator/value form. Nothing here is typed grammar: the user picks a
// column, picks an operator from that column's kind, and fills in a value.
export function FilterDialog({
  columns,
  kinds,
  initialColumn,
  loadValues,
  onAdd,
  onAddValues,
  onClose,
}: Props) {
  const [column, setColumn] = useState(initialColumn ?? columns[0] ?? "");
  const [op, setOp] = useState(() => {
    const first = initialColumn ?? columns[0] ?? "";
    const allowed = operatorsFor(kinds.get(first)).map((entry) => entry.token);
    return opForColumn(loadOps(), first, allowed);
  });
  const [value, setValue] = useState("");
  const [picked, setPicked] = useState<string[]>([]);
  const [source, setSource] = useState<ValueSource>({ options: [], sampled: false });
  const options: ValueOption[] = source.options;
  const [optionsBusy, setOptionsBusy] = useState(false);

  // The dialog owns the per-column fetch so switching the column reloads the list.
  useEffect(() => {
    if (!loadValues || column === "") {
      setSource({ options: [], sampled: false });
      return;
    }
    let alive = true;
    setOptionsBusy(true);
    setSource({ options: [], sampled: false });
    setPicked([]);
    loadValues(column)
      .then((values) => {
        if (alive) setSource(values);
      })
      .catch(() => {
        if (alive) setSource({ options: [], sampled: false });
      })
      .finally(() => {
        if (alive) setOptionsBusy(false);
      });
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [column, loadValues]);

  function loadOps() {
    try {
      return parseFilterOps(localStorage.getItem(FILTER_OP_KEY));
    } catch {
      return {};
    }
  }

  const persistOp = (forColumn: string, token: string) => {
    try {
      localStorage.setItem(FILTER_OP_KEY, JSON.stringify(rememberOp(loadOps(), forColumn, token)));
    } catch {
      // Memory is optional; filtering still works for this session.
    }
  };

  const ops = operatorsFor(kinds.get(column));
  const selectedOp = ops.find((entry) => entry.token === op) ?? ops[0];
  const needsValue = selectedOp?.needsValue ?? true;
  const clause = buildClause(column, op, value);

  const pickColumn = (next: string) => {
    setColumn(next);
    setPicked([]);
    const allowed = operatorsFor(kinds.get(next)).map((entry) => entry.token);
    setOp(opForColumn(loadOps(), next, allowed));
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="filter-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="filter-dialog-title">筛选行</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <div className="dialog-grid">
          <label>
            列
            <select value={column} onChange={(event) => pickColumn(event.target.value)}>
              {columns.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                  {kinds.get(entry) ? `（${kindLabel(kinds.get(entry))}）` : ""}
                </option>
              ))}
            </select>
          </label>
          <label>
            条件
            <select
              value={op}
              onChange={(event) => {
                setOp(event.target.value);
                persistOp(column, event.target.value);
              }}
            >
              {ops.map((entry) => (
                <option key={entry.token} value={entry.token}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          {needsValue ? (
            <label>
              值
              <input
                value={value}
                autoFocus
                onChange={(event) => setValue(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" && clause) {
                    onAdd(clause);
                    onClose();
                  }
                }}
                placeholder={kinds.get(column) === "number" ? "例如 1000" : "例如 paris"}
              />
            </label>
          ) : null}
        </div>
        <p className="hint">{selectedOp ? clausePreview(column, selectedOp, value) : ""}</p>

        {onAddValues ? (
          <section className="value-picker">
            <header className="value-picker-head">
              <strong>按值多选</strong>
              <span className="hint">
                {optionsBusy ? "读取该列的取值…" : valueSourceLabel(source)}
              </span>
            </header>
            {options.length > 0 ? (
              <>
                <div className="value-list" role="group" aria-label="可选值">
                  {options.map((option) => (
                    <label key={option.value} className="value-item">
                      <input
                        type="checkbox"
                        checked={picked.includes(option.value)}
                        onChange={() => setPicked((current) => toggleValue(current, option.value))}
                      />
                      <span className="value-text">{option.value}</span>
                      <span className="value-count">{option.count.toLocaleString()}</span>
                    </label>
                  ))}
                </div>
                <div className="value-actions">
                  <button className="link-button" onClick={() => setPicked(selectAllValues(options))}>
                    全选
                  </button>
                  <button className="link-button" onClick={() => setPicked([])}>
                    清空
                  </button>
                  <span className="hint">{valuePreview(column, picked)}</span>
                  <button
                    onClick={() => onAddValues(picked, column)}
                    disabled={picked.length === 0}
                    title="把勾选的值合成一个取值条件，无需输入"
                  >
                    {valuePickLabel(picked)}
                  </button>
                </div>
              </>
            ) : null}
          </section>
        ) : null}
        <footer className="dialog-actions">
          <p className="hint">填完「值」后按 Enter 可以直接筛选，不必再点下面的按钮。</p>
          <button
            onClick={() => {
              if (clause) {
                persistOp(column, op);
                onAdd(clause);
                onClose();
              }
            }}
            disabled={!clause}
          >
            添加筛选
          </button>
        </footer>
      </section>
    </div>
  );
}
