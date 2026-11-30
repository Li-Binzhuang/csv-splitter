import { useState } from "react";
import { reportUrl } from "../lib/api";
import { formatError } from "../lib/errors";
import {
  REPORT_SECTIONS,
  buildSpecText,
  selectedSections,
  specBrief,
  toggleSection,
} from "../lib/reportspec";

interface Props {
  path: string;
  columns: string[];
  files: string[];
  onClose: () => void;
}

// The report is built from checkboxes and dropdowns; the body the backend returns
// is rendered as HTML in an inline frame, never recomputed here.
export function ReportBuilderDialog({ path, columns, files, onClose }: Props) {
  const [title, setTitle] = useState("");
  const [choices, setChoices] = useState<Record<string, string | undefined>>({});
  const [format, setFormat] = useState<"md" | "html">("html");
  const [body, setBody] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const selected = selectedSections(choices);
  const specText = buildSpecText(title, selected);

  const run = async () => {
    if (selected.length === 0) {
      setError("tick at least one section");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const response = await fetch(reportUrl(path, { specText, format, title: title || undefined }));
      const text = await response.text();
      if (!response.ok) throw new Error(text.slice(0, 200) || `report -> ${response.status}`);
      setBody(text);
    } catch (problem) {
      setBody("");
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const setArg = (id: string, value: string) => setChoices({ ...choices, [id]: value });

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog report-builder" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>build a report</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>

        <div className="dialog-grid">
          <label>
            title
            <input value={title} onChange={(event) => setTitle(event.target.value)} size={24} />
          </label>
          <label>
            format
            <select value={format} onChange={(event) => setFormat(event.target.value as "md" | "html")}>
              <option value="html">html</option>
              <option value="md">markdown</option>
            </select>
          </label>
        </div>

        <ul className="report-sections">
          {REPORT_SECTIONS.map((section) => {
            const on = choices[section.id] !== undefined;
            return (
              <li key={section.id}>
                <label className="report-toggle">
                  <input
                    type="checkbox"
                    checked={on}
                    onChange={() => setChoices(toggleSection(choices, section))}
                  />
                  {section.label}
                </label>
                {on && section.arg === "columns" ? (
                  <select
                    multiple
                    value={(choices[section.id] ?? "").split(",").filter(Boolean)}
                    onChange={(event) => {
                      const picked = Array.from(event.target.selectedOptions).map((option) => option.value);
                      setArg(section.id, picked.join(","));
                    }}
                  >
                    {columns.map((column) => (
                      <option key={column} value={column}>
                        {column}
                      </option>
                    ))}
                  </select>
                ) : null}
                {on && section.arg === "column" ? (
                  <select value={choices[section.id] ?? ""} onChange={(event) => setArg(section.id, event.target.value)}>
                    <option value="">pick a column</option>
                    {columns.map((column) => (
                      <option key={column} value={column}>
                        {column}
                      </option>
                    ))}
                  </select>
                ) : null}
                {on && section.arg === "number" ? (
                  <input
                    value={choices[section.id] ?? ""}
                    onChange={(event) => setArg(section.id, event.target.value)}
                    placeholder="e.g. 10"
                    size={6}
                  />
                ) : null}
                {on && section.arg === "file" ? (
                  <select value={choices[section.id] ?? ""} onChange={(event) => setArg(section.id, event.target.value)}>
                    <option value="">pick a file</option>
                    {files.map((file) => (
                      <option key={file} value={file}>
                        {file}
                      </option>
                    ))}
                  </select>
                ) : null}
              </li>
            );
          })}
        </ul>

        <p className="hint">{specBrief(selected)}</p>
        {error ? <div className="error">{error}</div> : null}

        {body ? (
          format === "html" ? (
            <iframe className="report-preview" title="report" srcDoc={body} sandbox="" />
          ) : (
            <pre className="report-markdown">{body}</pre>
          )
        ) : null}

        <footer className="dialog-actions">
          <button onClick={() => void run()} disabled={busy || selected.length === 0}>
            build report
          </button>
        </footer>
      </section>
    </div>
  );
}
