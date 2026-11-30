import { useState } from "react";
import { addFormulaColumn } from "../lib/api";
import { formatError } from "../lib/errors";
import {
  SHAPES,
  buildFormula,
  shapeById,
  validColumnName,
} from "../lib/formulawizard";

interface Props {
  path: string;
  columns: string[];
  /** A formula typed in the formula bar: skip the wizard and compute this as a column. */
  seedFormula?: string | null;
  onClose: () => void;
  onApplied: (message: string) => void;
}

// Insert-a-function wizard: pick a shape, fill column/number slots, preview the
// formula, then let the backend append the computed column (one undo restores it).
export function FormulaColumnDialog({ path, columns, seedFormula, onClose, onApplied }: Props) {
  const [name, setName] = useState("");
  const [shapeId, setShapeId] = useState(SHAPES[0]?.id ?? "sum");
  const [args, setArgs] = useState<string[]>(["", ""]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const seeded = seedFormula?.trim() ?? "";
  const shape = shapeById(shapeId);
  const formula = seeded !== "" ? seeded : shape ? buildFormula(shapeId, args) : null;
  const nameOk = validColumnName(name);
  const slots = shape?.slots ?? [];
  const ready = formula !== null && nameOk;

  const setArg = (index: number, value: string) => {
    setArgs((current) => {
      const next = [...current];
      next[index] = value;
      return next;
    });
  };

  const apply = async () => {
    if (!ready || !formula) return;
    setBusy(true);
    setError("");
    try {
      await addFormulaColumn(path, name.trim(), formula);
      onApplied(`${name.trim()} = ${formula}`);
      onClose();
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>insert a function column</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>

        {seeded !== "" ? (
          <p className="hint">来自公式栏：{seeded}（由后端计算整列，可用 undo 撤销）</p>
        ) : null}
        <div className={seeded !== "" ? "dialog-grid hidden" : "dialog-grid"}>
          <label>
            new column
            <input
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="e.g. total"
              size={16}
            />
          </label>
          <label>
            function
            <select
              value={shapeId}
              onChange={(event) => {
                setShapeId(event.target.value);
                setArgs(["", ""]);
              }}
            >
              {SHAPES.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.group} · {entry.label}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="dialog-grid">
          {slots.map((slot, index) =>
            slot === "column" ? (
              <label key={index}>
                column {index + 1}
                <select value={args[index] ?? ""} onChange={(event) => setArg(index, event.target.value)}>
                  <option value="">pick a column</option>
                  {columns.map((column) => (
                    <option key={column} value={column}>
                      {column}
                    </option>
                  ))}
                </select>
              </label>
            ) : (
              <label key={index}>
                number {index + 1}
                <input
                  value={args[index] ?? ""}
                  onChange={(event) => setArg(index, event.target.value)}
                  size={8}
                />
              </label>
            ),
          )}
        </div>

        <p className="hint">
          {formula ? `${name.trim() || "(name)"} = ${formula}` : "fill every slot to see the formula"}
        </p>
        {name && !nameOk ? <div className="error">the column name must start with a letter</div> : null}
        {error ? <div className="error">{error}</div> : null}
        <p className="hint">the backend evaluates this per row; one undo removes the column.</p>

        <footer className="dialog-actions">
          <button onClick={() => void apply()} disabled={busy || !ready}>
            add column
          </button>
        </footer>
      </section>
    </div>
  );
}
