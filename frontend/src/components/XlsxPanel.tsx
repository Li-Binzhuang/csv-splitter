import { useState } from "react";
import { ApiError, fileUrl, xlsxPreview, type XlsxPreview } from "../lib/api";

interface Props {
  path: string;
}

// M5: xlsx stays on the backend. The panel asks /xlsx for a converted window and
// offers the original file as a download; it never parses a workbook itself.
export function XlsxPanel({ path }: Props) {
  const [sheet, setSheet] = useState("");
  const [preview, setPreview] = useState<XlsxPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const load = async () => {
    setBusy(true);
    setError("");
    try {
      setPreview(
        await xlsxPreview({ path, sheet: sheet.trim() || undefined, limit: 50 }),
      );
    } catch (problem) {
      setPreview(null);
      setError(problem instanceof ApiError ? problem.message : String(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="xlsx-panel">
      <h2>xlsx preview</h2>
      <p className="hint">
        {path} — converted by the backend importer, windowed like a CSV; the original
        file is only read.
      </p>
      <div className="report-controls">
        <label>
          sheet
          <input
            value={sheet}
            placeholder="first sheet (or a name)"
            onChange={(event) => setSheet(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") void load();
            }}
            size={18}
          />
        </label>
        <button onClick={() => void load()} disabled={busy}>
          preview
        </button>
        <a className="link-button" href={fileUrl(path)}>
          download original
        </a>
        {preview ? (
          <span className="matched">
            {preview.total.toLocaleString()} rows · limit {preview.limit}
            {preview.sheet ? ` · sheet ${preview.sheet}` : ""}
          </span>
        ) : null}
      </div>

      {error ? <div className="error">{error}</div> : null}

      {preview ? (
        <div className="grid-wrap">
          <table className="grid">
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
                    <td key={cellIndex}>{cell}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <p className="hint">press preview to read this workbook.</p>
      )}
    </section>
  );
}
