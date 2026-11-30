import { useEffect, useState } from "react";
import { rows, type BookResponse, type RowsResponse } from "../lib/api";
import { formatBytes, formatCount } from "../lib/book";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  sheets: BookResponse["sheets"];
  onOpen?: (name: string) => void;
}

const PREVIEW_ROWS = 5;

// A thumbnail of the open sheet: the first rows and the shapes the backend
// reports, so picking a sheet does not mean guessing from a file name. Nothing
// here parses or computes; `/rows` and `/book` are the only sources.
export function SheetPreviewPanel({ path, sheets, onOpen }: Props) {
  const [preview, setPreview] = useState<RowsResponse | null>(null);
  const [error, setError] = useState("");
  // `/book` reports absolute paths; the grid asks for root-relative ones.
  const relative = path.replace(/^\.?\//, "");
  const current = sheets.find((sheet) => {
    const name = sheet.path.split("/").pop() ?? sheet.path;
    return name === relative;
  });

  useEffect(() => {
    let alive = true;
    setPreview(null);
    setError("");
    rows({ path, start: 0, count: PREVIEW_ROWS })
      .then((result) => {
        if (alive) setPreview(result);
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  return (
    <section className="sheet-preview">
      <h2>sheet preview</h2>
      <p className="hint">
        {current
          ? `${current.name} · ${formatCount(current.rows)} rows · ${formatCount(current.columns)} columns · ${formatBytes(current.bytes)}`
          : path}
      </p>

      {preview ? (
        <>
          <div className="mini-grid-wrap">
            <table className="mini-grid preview-grid">
              <thead>
                <tr>
                  <th className="row-number">#</th>
                  {preview.columns.map((column) => (
                    <th key={column}>{column}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {preview.rows.map((row, index) => (
                  <tr key={index}>
                    <td className="row-number">{index + 1}</td>
                    {row.map((cell, cellIndex) => (
                      <td key={cellIndex} title={cell}>
                        {cell === "" ? <span className="empty">(empty)</span> : cell}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="hint">
            first {PREVIEW_ROWS} of {formatCount(preview.total)} row(s) · scroll the grid for the rest
          </p>
        </>
      ) : (
        <p className="hint">{error || "loading a window from the backend…"}</p>
      )}

      {sheets.length > 1 && onOpen ? (
        <div className="preview-sheets">
          <span className="hint">other sheets in this folder</span>
          <ul>
            {sheets
              .filter((sheet) => (sheet.path.split("/").pop() ?? sheet.path) !== relative)
              .slice(0, 8)
              .map((sheet) => (
                <li key={sheet.path}>
                  <button className="link-button" onClick={() => onOpen(sheet.name)}>
                    {sheet.name}
                  </button>
                  <span className="hint"> · {formatCount(sheet.rows)} rows</span>
                </li>
              ))}
          </ul>
        </div>
      ) : null}
      {error ? <div className="error">{error}</div> : null}
    </section>
  );
}
