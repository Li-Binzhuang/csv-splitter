import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { addFormulaColumn } from "../lib/api";
import { formatError } from "../lib/errors";
import {
  SHAPES,
  buildFormula,
  shapeById,
  validColumnName,
  wizardGroupLabel,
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
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="formula-column-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="formula-column-dialog-title">插入函数列</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        {seeded !== "" ? (
          <p className="hint">来自公式栏：{seeded}（由后端计算整列，可用 undo 撤销）</p>
        ) : null}
        <div className={seeded !== "" ? "dialog-grid hidden" : "dialog-grid"}>
          <label>
            新列名
            <input
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="例如：合计"
              size={16}
            />
          </label>
          <label>
            函数
            <select
              value={shapeId}
              onChange={(event) => {
                setShapeId(event.target.value);
                setArgs(["", ""]);
              }}
            >
              {SHAPES.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {wizardGroupLabel(entry.group)} · {entry.label}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="dialog-grid">
          {slots.map((slot, index) =>
            slot === "column" ? (
              <label key={index}>
                列 {index + 1}
                <select value={args[index] ?? ""} onChange={(event) => setArg(index, event.target.value)}>
                  <option value="">选择列</option>
                  {columns.map((column) => (
                    <option key={column} value={column}>
                      {column}
                    </option>
                  ))}
                </select>
              </label>
            ) : (
              <label key={index}>
                数字 {index + 1}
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
          {formula ? `${name.trim() || "（列名）"} = ${formula}` : "把每个槽都填上，这里会显示将要计算的内容"}
        </p>
        {name && !nameOk ? <div className="error">列名必须以字母开头</div> : null}
        {error ? <div className="error">{error}</div> : null}
        <p className="hint">由后端逐行计算，一步撤销就能删掉这一列。</p>

        <footer className="dialog-actions">
          <button onClick={() => void apply()} disabled={busy || !ready}>
            添加列
          </button>
        </footer>
      </section>
    </div>
  );
}
