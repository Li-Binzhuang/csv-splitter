import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ApiError,
  filter as fetchFilter,
  journal as fetchJournal,
  previewEdit,
  redo,
  rows as fetchRows,
  rowsByKeys,
  schema as fetchSchema,
  search as fetchSearch,
  setCellOps,
  setCellWithExpect,
  undo,
  type EditPreview,
  type JournalResponse,
  type RowsResponse,
  type SchemaResponse,
} from "../lib/api";

const PAGE_SIZE = 100;

interface Query {
  where: string;
  order: string;
}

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
  const [original, setOriginal] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  const [whereDraft, setWhereDraft] = useState("");
  const [orderDraft, setOrderDraft] = useState("");
  const [query, setQuery] = useState<Query>({ where: "", order: "" });
  const [matched, setMatched] = useState<number | null>(null);
  const [searchTerm, setSearchTerm] = useState("");
  const [searchHit, setSearchHit] = useState<number | null>(null);
  const [keyDraft, setKeyDraft] = useState("");
  const [trackedKey, setTrackedKey] = useState("");
  const [trackedRow, setTrackedRow] = useState<number | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const refreshWindow = useCallback(
    async (nextStart: number) => {
      setState("loading");
      try {
        const [rowsResult, schemaResult, journalResult] = await Promise.all([
          fetchRows({
            path,
            start: nextStart,
            count: PAGE_SIZE,
            where: query.where || undefined,
            order: query.order || undefined,
          }),
          fetchSchema(path),
          fetchJournal(path),
        ]);
        setWindow(rowsResult);
        setSchema(schemaResult);
        setJournal(journalResult);
        setState("ready");
        setError("");
        if (trackedKey) {
          const located = await rowsByKeys(path, trackedKey);
          const found = located.rowNumbers[0];
          if (found === undefined) {
            setNotice(`${trackedKey} is gone (deleted elsewhere)`);
            setTrackedRow(null);
          } else if (trackedRow !== null && found - 1 !== trackedRow) {
            // The row survived but moved: report it instead of silently repainting.
            setNotice(`${trackedKey} moved from row ${trackedRow + 1} to ${found}`);
            setTrackedRow(found - 1);
          }
        }
        if (query.where) {
          const filtered = await fetchFilter(path, query.where);
          setMatched(filtered.matched);
        } else {
          setMatched(null);
        }
      } catch (problem) {
        setState("error");
        setError(problem instanceof ApiError ? problem.message : String(problem));
        setMatched(null);
      }
    },
    [path, query, trackedKey, trackedRow],
  );

  useEffect(() => {
    setStart(0);
    setSelection(null);
    setPreview(null);
    setPendingOps(null);
    void refreshWindow(0);
  }, [path, query, refreshWindow]);

  const applyQuery = () => {
    setQuery({ where: whereDraft.trim(), order: orderDraft.trim() });
  };

  const clearQuery = () => {
    setWhereDraft("");
    setOrderDraft("");
    setSearchTerm("");
    setSearchHit(null);
    setQuery({ where: "", order: "" });
  };

  const goToKey = async () => {
    const key = keyDraft.trim();
    if (!key) return;
    setBusy(true);
    setNotice("");
    try {
      const located = await rowsByKeys(path, key);
      if (located.missing.length > 0 || located.rowNumbers.length === 0) {
        setNotice(`${key} is not in this sheet (missing)`);
      } else {
        const row = located.rowNumbers[0] - 1;
        setTrackedKey(key);
        setTrackedRow(row);
        setNotice(`${key} is at row ${located.rowNumbers[0]} now`);
        go(row);
      }
    } catch (problem) {
      setNotice(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  const runSearch = async () => {
    const term = searchTerm.trim();
    if (!term) return;
    setBusy(true);
    setNotice("");
    try {
      const result = await fetchSearch({ path, q: term, limit: 5_000 });
      if (result.matched === 0) {
        setSearchHit(null);
        setNotice(`search "${term}": no matches (${result.scanned} scanned)`);
      } else {
        // Search row numbers are 1-based; /rows windows are zero-based.
        const first = result.rows[0] - 1;
        setSearchHit(first);
        setNotice(
          `search "${term}": ${result.matched} match(es)${result.truncated ? " (truncated)" : ""}`,
        );
        go(first);
      }
    } catch (problem) {
      setNotice(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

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
    const key = window?.rowKeys?.[row - start];
    if (key) {
      setTrackedKey(key);
      setTrackedRow(row);
    }
    setSelection({ row, col });
    setDraft(current);
    setOriginal(current);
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
    if (!pendingOps || !selection) return;
    setBusy(true);
    setNotice("");
    try {
      // Compare-and-set: the value we saw when editing started is the expectation.
      await setCellWithExpect({
        path,
        row: selection.row,
        column: columns[selection.col] ?? "",
        value: draft ?? "",
        expect: original,
      });
      setPreview(null);
      setPendingOps(null);
      setDraft(null);
      setSelection(null);
      setNotice("applied 1 cell (compare-and-set ok)");
      await refreshWindow(start);
    } catch (problem) {
      if (problem instanceof ApiError && problem.status === 409) {
        setNotice("that cell changed since you opened it — nothing was written; reloaded");
        setPreview(null);
        setPendingOps(null);
        setDraft(null);
        setSelection(null);
        await refreshWindow(start);
      } else {
        setNotice(problem instanceof ApiError ? problem.message : String(problem));
      }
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

      <section className="filters">
        <label>
          where
          <input
            value={whereDraft}
            placeholder="city=paris, amount>30, name~bet"
            onChange={(event) => setWhereDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") applyQuery();
            }}
            size={30}
          />
        </label>
        <label>
          order
          <input
            value={orderDraft}
            placeholder="amount:desc or city,amount:desc"
            onChange={(event) => setOrderDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") applyQuery();
            }}
            size={22}
          />
        </label>
        <button onClick={applyQuery} disabled={busy}>
          apply
        </button>
        <button onClick={clearQuery} disabled={busy}>
          clear
        </button>
        <span className="spacer" />
        <label>
          search
          <input
            value={searchTerm}
            placeholder="find text in any column"
            onChange={(event) => setSearchTerm(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") void runSearch();
            }}
            size={24}
          />
        </label>
        <button onClick={() => void runSearch()} disabled={busy || !searchTerm.trim()}>
          find
        </button>
        <label>
          key
          <input
            value={keyDraft}
            placeholder="b:12"
            onChange={(event) => setKeyDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") void goToKey();
            }}
            size={10}
          />
        </label>
        <button onClick={() => void goToKey()} disabled={busy || !keyDraft.trim()}>
          locate
        </button>
        <span className="matched">
          {matched === null ? "" : `${matched.toLocaleString()} matched`}
          {searchHit !== null ? ` · hit at row ${searchHit + 1}` : ""}
        </span>
      </section>

      {query.where || query.order ? (
        <div className="query-pill">
          {query.where ? <span>where: {query.where}</span> : null}
          {query.order ? <span>order: {query.order}</span> : null}
        </div>
      ) : null}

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
