// Named report templates: the chosen sections, title and format per sheet.
// Rendering stays on the backend; a template only replays those choices.

export const REPORT_TEMPLATES_V1 = "csvx.reporttemplates.v1";

export interface ReportTemplate {
  name: string;
  path: string;
  title: string;
  format: "md" | "html";
  choices: Record<string, string | undefined>;
}

export type TemplateMap = Record<string, ReportTemplate>;

export function parseTemplates(raw: string | null): TemplateMap {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: TemplateMap = {};
    for (const [key, entry] of Object.entries(value)) {
      if (typeof entry !== "object" || entry === null) continue;
      const item = entry as Record<string, unknown>;
      out[key] = {
        name: typeof item.name === "string" ? item.name : key,
        path: typeof item.path === "string" ? item.path : "",
        title: typeof item.title === "string" ? item.title : "",
        format: item.format === "md" ? "md" : "html",
        choices:
          typeof item.choices === "object" && item.choices !== null
            ? (item.choices as Record<string, string | undefined>)
            : {},
      };
    }
    return out;
  } catch {
    return {};
  }
}

export function saveTemplate(map: TemplateMap, template: ReportTemplate): TemplateMap {
  return { ...map, [template.name]: template };
}

export function removeTemplate(map: TemplateMap, name: string): TemplateMap {
  const next = { ...map };
  delete next[name];
  return next;
}

export function templatesFor(map: TemplateMap, path: string): ReportTemplate[] {
  return Object.values(map)
    .filter((template) => template.path === path)
    .sort((a, b) => a.name.localeCompare(b.name));
}

export function templateSummary(template: ReportTemplate): string {
  const sections = Object.keys(template.choices).length;
  return `${sections} 个区块 · ${template.format.toUpperCase()}`;
}
