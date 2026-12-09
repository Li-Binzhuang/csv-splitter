import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { filter, querySql } from "../lib/api";
import { formatError } from "../lib/errors";
import {
  boundsLabel,
  buildRangeFilter,
  clampRange,
  describeRange,
  parseBounds,
  sliderStep,
  type RangeBounds,
  type RangePick,
} from "../lib/rangefilter";

interface Props {
  path: string;
  columns: string[];
  onApply: (clauses: string[], message: string) => void;
  onClose: () => void;
}

// Two sliders over the column's real range: drag the ends, see the condition in
// words, optionally count the matching rows, then apply — no numbers typed as
// syntax, no expression to remember.
export function RangeFilterDialog({ path, columns, onApply, onClose }: Props) {
  const [column, setColumn] = useState(columns[0] ?? "");
  const [bounds, setBounds] = useState<RangeBounds | null>(null);
  const [pick, setPick] = useState<RangePick | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [matched, setMatched] = useState<number | null>(null);

  useEffect(() => {
    if (column === "") return;
    let alive = true;
    setBusy(true);
    setError("");
    setMatched(null);
    setBounds(null);
    setPick(null);
    querySql(path, `SELECT MIN("${column.replace(/"/g, '""')}") AS lo, MAX("${column.replace(/"/g, '""')}") AS hi FROM t`, 1)
      .then((result) => {
        if (!alive) return;
        const found = parseBounds(result.rows);
        if (!found) {
          setError("这一列没有可用的数值范围");
          return;
        }
        setBounds(found);
        setPick({ lo: found.lo, hi: found.hi });
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      })
      .finally(() => {
        if (alive) setBusy(false);
      });
    return () => {
      alive = false;
    };
  }, [column, path]);

  const clauses = bounds && pick ? buildRangeFilter(column, pick, bounds) : [];
  const step = bounds ? sliderStep(bounds) : 1;
  const description = bounds && pick ? describeRange(column, pick, bounds) : "";

  const setBound = (which: "lo" | "hi", value: number) => {
    if (!bounds || !pick) return;
    setMatched(null);
    setPick(which === "lo" ? clampRange({ lo: value, hi: pick.hi }, bounds) : clampRange({ lo: pick.lo, hi: value }, bounds));
  };

  const count = async () => {
    if (clauses.length === 0) {
      setMatched(null);
      return;
    }
    setBusy(true);
    try {
      const result = await filter(path, clauses.join("|"), 1);
      setMatched(result.matched);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog range-dialog" role="dialog" aria-modal="true" aria-labelledby="range-filter-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="range-filter-dialog-title">数值区间筛选</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <label>
          数值列
          <select value={column} onChange={(event) => setColumn(event.target.value)}>
            {columns.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>

        {busy && bounds === null ? <p className="hint">读取这一列的取值范围…</p> : null}
        {error ? <div className="error">{error}</div> : null}

        {bounds && pick ? (
          <>
            <p className="hint">{boundsLabel(bounds)}</p>
            <div className="range-row">
              <label>
                下限
                <input
                  type="number"
                  value={pick.lo}
                  step={step}
                  min={bounds.lo}
                  max={bounds.hi}
                  onChange={(event) => setBound("lo", Number(event.target.value))}
                />
              </label>
              <input
                className="range-slider"
                type="range"
                aria-label="下限"
                min={bounds.lo}
                max={bounds.hi}
                step={step}
                value={pick.lo}
                onChange={(event) => setBound("lo", Number(event.target.value))}
              />
            </div>
            <div className="range-row">
              <label>
                上限
                <input
                  type="number"
                  value={pick.hi}
                  step={step}
                  min={bounds.lo}
                  max={bounds.hi}
                  onChange={(event) => setBound("hi", Number(event.target.value))}
                />
              </label>
              <input
                className="range-slider"
                type="range"
                aria-label="上限"
                min={bounds.lo}
                max={bounds.hi}
                step={step}
                value={pick.hi}
                onChange={(event) => setBound("hi", Number(event.target.value))}
              />
            </div>
            <p className="hint" aria-live="polite">
              条件：{description}
              {matched === null ? "" : ` · 命中 ${matched.toLocaleString()} 行`}
            </p>
          </>
        ) : null}

        <footer className="dialog-actions">
          <button onClick={() => void count()} disabled={busy || clauses.length === 0}>
            试算命中
          </button>
          <button
            onClick={() => {
              onApply(clauses, description);
              onClose();
            }}
            disabled={bounds === null || clauses.length === 0}
            title={clauses.length === 0 ? "整个范围不会筛掉任何行" : "把这两个边界作为筛选条件"}
          >
            应用区间
          </button>
          <button
            onClick={() => {
              if (bounds) setPick({ lo: bounds.lo, hi: bounds.hi });
              setMatched(null);
            }}
            disabled={bounds === null}
          >
            复位
          </button>
          <button className="link-button" onClick={onClose}>
            完成
          </button>
        </footer>
      </section>
    </div>
  );
}
