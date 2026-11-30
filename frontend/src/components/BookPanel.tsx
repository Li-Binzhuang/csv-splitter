import { useState } from "react";
import { book, type BookResponse } from "../lib/api";
import { formatBytes, formatCount, summarizeBook } from "../lib/book";
import { formatError } from "../lib/errors";
import { CollapsibleSection } from "./CollapsibleSection";

// `/book` scans the served root and reports each sheet's size and shape; the
// panel is a read-only index that helps pick a file without guessing names.
export function BookPanel({ onOpen }: { onOpen?: (path: string) => void }) {
  const [scan, setScan] = useState<BookResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const load = async () => {
    setBusy(true);
    setError("");
    try {
      setScan(await book(undefined, 200));
    } catch (problem) {
      setScan(null);
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <CollapsibleSection id="book" title="workbook index" className="book-panel">
      <div className="report-controls">
        <button onClick={() => void load()} disabled={busy}>
          scan root
        </button>
        {scan ? <span className="matched">{summarizeBook(scan)}</span> : null}
      </div>
      {error ? <div className="error">{error}</div> : null}
      {scan ? (
        <table className="book-table">
          <thead>
            <tr>
              <th>sheet</th>
              <th>rows</th>
              <th>columns</th>
              <th>size</th>
              <th>state</th>
            </tr>
          </thead>
          <tbody>
            {scan.sheets.slice(0, 50).map((sheet) => (
              <tr key={sheet.path}>
                <td>
                  {onOpen ? (
                    <button className="link-button" onClick={() => onOpen(sheet.name)}>
                      {sheet.name}
                    </button>
                  ) : (
                    sheet.name
                  )}
                </td>
                <td>{formatCount(sheet.rows)}</td>
                <td>{formatCount(sheet.columns)}</td>
                <td>{formatBytes(sheet.bytes)}</td>
                <td>
                  {(sheet.edits ?? 0) > 0 ? `${sheet.edits} edit(s)` : "clean"}
                  {sheet.indexed ? " · indexed" : ""}
                  {sheet.styled ? " · styled" : ""}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p className="hint">scan lists every sheet the backend can read under its root.</p>
      )}
    </CollapsibleSection>
  );
}
