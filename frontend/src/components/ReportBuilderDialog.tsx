import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { parseTemplates, removeTemplate, saveTemplate, templateSummary, templatesFor, type ReportTemplate, type TemplateMap, REPORT_TEMPLATES_V1 } from "../lib/reporttemplate";
import { printReport } from "../lib/reportpdf";
import { previewLineCount, previewSummary } from "../lib/reportpreview";
import { reportUrl } from "../lib/api";
import { exportByteNote } from "../lib/exportbytes";
import { formatError } from "../lib/errors";
import {
  REPORT_SECTIONS,
  buildSpecText,
  selectedSections,
  specBrief,
  toggleSection,
} from "../lib/reportspec";

function loadTemplates(): TemplateMap {
  try {
    return parseTemplates(localStorage.getItem(REPORT_TEMPLATES_V1));
  } catch {
    return {};
  }
}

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
  const [templates, setTemplates] = useState<TemplateMap>(() => loadTemplates());
  const [templateName, setTemplateName] = useState("");

  const selected = selectedSections(choices);
  const specText = buildSpecText(title, selected);

  const run = async (
    specOverride?: string,
    formatOverride?: "md" | "html",
    titleOverride?: string,
  ) => {
    const spec = specOverride ?? specText;
    const output = formatOverride ?? format;
    if (spec === "") {
      setError("至少勾选一个小节");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const response = await fetch(
        reportUrl(path, { specText: spec, format: output, title: (titleOverride ?? title) || undefined }),
      );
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

  const persistTemplates = (next: TemplateMap) => {
    setTemplates(next);
    try {
      localStorage.setItem(REPORT_TEMPLATES_V1, JSON.stringify(next));
    } catch {
      setError("模板已保存在本次会话，但浏览器存储不可用（刷新后会丢）——请先导出模板留档");
    }
  };

  const saveCurrentTemplate = () => {
    const name = templateName.trim();
    if (!name) return;
    const template: ReportTemplate = { name, path, title, format, choices };
    persistTemplates(saveTemplate(templates, template));
    setTemplateName("");
  };

  const applyTemplate = (template: ReportTemplate) => {
    setTitle(template.title);
    setChoices(template.choices);
    setFormat(template.format);
    const selected = selectedSections(template.choices);
    void run(buildSpecText(template.title, selected), template.format, template.title);
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog report-builder" role="dialog" aria-modal="true" aria-labelledby="report-builder-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="report-builder-dialog-title">生成报表</h2>
          <button className="link-button" onClick={onClose}>
            关闭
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
                    <option value="">选择列</option>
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
                    placeholder="例如：10"
                    size={6}
                  />
                ) : null}
                {on && section.arg === "file" ? (
                  <select value={choices[section.id] ?? ""} onChange={(event) => setArg(section.id, event.target.value)}>
                    <option value="">选择文件</option>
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

        {body ? <p className="hint">{previewSummary(title, previewLineCount(body))}</p> : null}
        {body ? (
          <p className="hint">{exportByteNote({ edits: 0, generated: "报告" })}</p>
        ) : null}
        {body ? (
          format === "html" ? (
            <iframe className="report-preview" title="report" srcDoc={body} sandbox="" />
          ) : (
            <pre className="report-markdown">{body}</pre>
          )
        ) : null}

        <section className="report-templates">
          <div className="report-template-save">
            <input
              value={templateName}
              placeholder="模板名，如：周报"
              onChange={(event) => setTemplateName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") saveCurrentTemplate();
              }}
            />
            <button className="button-link" onClick={saveCurrentTemplate} disabled={!templateName.trim()}>
              保存模板
            </button>
          </div>
          {templatesFor(templates, path).length === 0 ? (
            <p className="hint">还没有报表模板。</p>
          ) : (
            templatesFor(templates, path).map((template) => (
              <div className="report-template-item" key={template.name}>
                <strong>{template.name}</strong>
                <span className="hint">{templateSummary(template)}</span>
                <button
                  className="button-link"
                  onClick={() => applyTemplate(template)}
                  disabled={busy}
                  title="只把模板套回构建器，不会重新取数；要刷新数据请点「刷新」"
                >
                  套用模板
                </button>
                <button
                  className="button-link"
                  onClick={() => persistTemplates(removeTemplate(templates, template.name))}
                >
                  删除
                </button>
              </div>
            ))
          )}
        </section>

        <footer className="dialog-actions">
          {body && format === "html" ? (
            <button
              onClick={() => {
                try {
                  printReport(body, title || "csvx 报表");
                } catch (problem) {
                  setError(formatError(problem));
                }
              }}
            >
              打印 / 保存 PDF
            </button>
          ) : null}
          <button onClick={() => void run()} disabled={busy || selected.length === 0}>
            生成
          </button>
        </footer>
      </section>
    </div>
  );
}
