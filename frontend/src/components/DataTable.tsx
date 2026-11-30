import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ApiError,
  applyEdit,
  journal as fetchJournal,
  previewEdit,
  redo,
  rows as fetchRows,
  schema as fetchSchema,
  setCellOps,
  undo,
  type EditPreview,
  type JournalResponse,
  type RowsResponse,
  type SchemaResponse,
} from "../lib/api";

const PAGE_SIZE = 100;

type LoadState = "idle" | "loading" | "ready" | "error";

interface Props {
  path: string;
}

interface Selection {
  row: number;
  col: number;
}

export function DataTable({ path }: Props) {
  const [state, setState] = useState<LoadState>("idle");
  const [error, setError] = useState<string>("");
  const [schema, setSchema] = useState<SchemaResponse | null>(null);
  const [window, setWindow] = useState<RowsResponse | null>(null);
  const [start, setStart] = useState(0);
  const [journal, setJournal] = useState<JournalResponse | null>(null);
  const [selection, setSelection] = useState<Selection | null>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const [preview, setPreview] = useState<EditPreview | null>(null);
  const [pendingOps, setPendingOps] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const inputRef = useRef<HTMLInputElement | null>(null);

  const refreshWindow = useCallback(
    async (nextStart: number) => {
      setState("loading");
      try {
        const [rowsResult, schemaResult, journalResult] = await Promise.all([
          fetchRows({ path, start: nextStart, count: PAGE_SIZE }),
          fetchSchema(path),
          fetchJournal(path),
        ]);
        setWindow(rowsResult);
        setSchema(schemaResult);
        setJournal(journalResult);
        setState("ready");
        setError("");
      } catch (problem) {
        setState("error");
        setError(problem instanceof ApiError ? problem.message : String(problem));
      }
    },
    [path],
  );

  useEffect(() => {
    setStart(0);
    setSelection(null);
    setPreview(null);
    setPendingOps(null);
    void refreshWindow(0);
  }, [path, refreshWindow]);

  const columns = useMemo(() => {
    if (window?.columns?.length) return window.columns;
    return schema?.columns.map((column) => column.name) ?? [];
  }, [schema, window]);

  const kinds = useMemo(() => {
    const map = new Map<string, string>();
    schema?.columns.forEach((column) => {
      map.set(column.name, column.kind ?? "");
    });
    return map;
  }, [schema]);

  const total = window?.total ?? 0;
  const pageFrom = total === 0 ? 0 : start + 1;
  const pageTo = start + (window?.rows.length ?? 0);

  const go = (nextStart: number) => {
    const clamped = Math.max(0, nextStart);
    setStart(clamped);
    setSelection(null);
    setPreview(null);
    setPendingOps(null);
    void refreshWindow(clamped);
  };

  const beginEdit = (row: number, col: number, current: string) => {
    setSelection({ row, col });
    setDraft(current);
    setPreview(null);
    setPendingOps(null);
    setTimeout(() => inputRef.current?.focus(), 0);
  };

  const stageEdit = async () => {
    if (!selection || draft === null) return;
    const ops = setCellOps(selection.row, columns[selection.col] ?? "", draft);
    setBusy(true);
    setNotice("");
    try {
      const result = await previewEdit(path, ops);
      setPreview(result);
      setPendingOps(ops);
    } catch (problem) {
      setPreview(null);
      setPendingOps(null);
      setNotice(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  const confirmEdit = async () => {
    if (!pendingOps) return;
    setBusy(true);
    setNotice("");
    try {
      const result = await applyEdit(path, pendingOps);
      setPreview(null);
      setPendingOps(null);
      setDraft(null);
      setSelection(null);
      setNotice(`applied ${result.applied ?? 1} operation(s)`);
      await refreshWindow(start);
    } catch (problem) {
      setNotice(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  const runHistory = async (direction: "undo" | "redo") => {
    setBusy(true);
    setNotice("");
    try {
      const result = direction === "undo" ? await undo(path) : await redo(path);
      setNotice(`${direction}: ${result.applied ?? 0} operation(s)`);
      await refreshWindow(start);
    } catch (problem) {
      setNotice(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="workbench">
      <header className="toolbar">
        <button onClick={() => go(0)} disabled={busy || start === 0}>
          ⏮ first
        </button>
        <button onClick={() => go(start - PAGE_SIZE)} disabled={busy || start === 0}>
          ◀ prev
        </button>
        <span className="range">
          {pageFrom}–{pageTo} / {total.toLocaleString()} rows
        </span>
        <button
          onClick={() => go(start + PAGE_SIZE)}
          disabled={busy || pageTo >= total}
        >
          next ▶
        </button>
        <button
          onClick={() => go(Math.max(0, Math.floor((total - 1) / PAGE_SIZE) * PAGE_SIZE))}
          disabled={busy || total === 0}
        >
          last ⏭
        </button>
        <span className="spacer" />
        <span className="journal-state">
          journal {journal?.count ?? 0} ops · redo {journal?.redoCount ?? 0}
        </span>
        <button
          onClick={() => void runHistory("undo")}
          disabled={busy || !journal?.canUndo}
        >
          ↶ undo
        </button>
        <button
          onClick={() => void runHistory("redo")}
          disabled={busy || !journal?.canRedo}
        >
          ↷ redo
        </button>
      </header>

      {notice ? <div className="notice">{notice}</div> : null}
      {state === "error" ? <div className="error">{error}</div> : null}

      <div className="grid-wrap">
        <table className="grid">
          <thead>
            <tr>
              <th className="row-number">#</th>
              {columns.map((column) => (
                <th key={column} title={kinds.get(column) || column}>
                  {column}
                  {kinds.get(column) ? <em>{kinds.get(column)}</em> : null}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {(window?.rows ?? []).map((row, rowIndex) => {
              const rowNumber = start + rowIndex;
              return (
                <tr key={rowNumber}>
                  <td className="row-number">{rowNumber + 1}</td>
                  {columns.map((_, colIndex) => {
                    const value = row[colIndex] ?? "";
                    const editing =
                      selection?.row === rowNumber && selection?.col === colIndex;
                    return (
                      <td
                        key={colIndex}
                        onClick={() => beginEdit(rowNumber, colIndex, value)}
                        className={editing ? "editing" : ""}
                      >
                        {editing ? (
                          <input
                            ref={inputRef}
                            value={draft ?? ""}
                            onChange={(event) => setDraft(event.target.value)}
                            onKeyDown={(event) => {
                              if (event.key === "Enter") void stageEdit();
                              if (event.key === "Escape") {
                                setDraft(null);
                                setSelection(null);
                                setPreview(null);
                              }
                            }}
                            onBlur={() => {
                              if (pendingOps === null) void stageEdit();
                            }}
                          />
                        ) : (
                          value
                        )}
                      </td>
                    );
                  })}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      {preview ? (
        <aside className="preview">
          <h3>preview · nothing written yet</h3>
          <p>
            operations {preview.operations} · rows {preview.rows} → {preview.rowsAfter} ·
            delta {preview.rowDelta} · affected rows {preview.affectedRows}
          </p>
          <p>
            journal +{preview.journalBytes} bytes · hash{" "}
            <code>{preview.journalHash.slice(0, 12)}</code> · atomic
          </p>
          <div className="preview-actions">
            <button onClick={() => void confirmEdit()} disabled={busy || !preview.wouldApply}>
              apply
            </button>
            <button
              onClick={() => {
                setPreview(null);
                setPendingOps(null);
              }}
              disabled={busy}
            >
              cancel
            </button>
          </div>
        </aside>
      ) : null}

      {journal && journal.operations.length > 0 ? (
        <aside className="journal">
          <h3>journal (shared with CLI)</h3>
          <ul>
            {journal.operations
              .slice(-6)
              .reverse()
              .map((op, index) => (
                <li key={`${op.tag}-${index}`}>
                  <span>{op.tag}</span> {op.description}
                </li>
              ))}
          </ul>
        </aside>
      ) : null}
    </section>
  );
}
