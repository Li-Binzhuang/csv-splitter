// Named column-width + row-height combinations, per sheet. Applying one writes
// the same stores the grid uses for manual resizes.

export const SIZE_TEMPLATES_V1 = "csvx.sizetemplates.v1";

export interface SizeTemplate {
  name: string;
  path: string;
  widths: Record<string, number>;
  height: number | null;
}

export type SizeTemplateMap = Record<string, SizeTemplate>;

export function parseSizeTemplates(raw: string | null): SizeTemplateMap {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: SizeTemplateMap = {};
    for (const [key, entry] of Object.entries(value)) {
      if (typeof entry !== "object" || entry === null) continue;
      const item = entry as Record<string, unknown>;
      const widths: Record<string, number> = {};
      if (typeof item.widths === "object" && item.widths !== null) {
        for (const [column, width] of Object.entries(item.widths as Record<string, unknown>)) {
          if (typeof width === "number" && Number.isFinite(width)) widths[column] = width;
        }
      }
      out[key] = {
        name: typeof item.name === "string" ? item.name : key,
        path: typeof item.path === "string" ? item.path : "",
        widths,
        height: typeof item.height === "number" && Number.isFinite(item.height) ? item.height : null,
      };
    }
    return out;
  } catch {
    return {};
  }
}

export function saveSizeTemplate(map: SizeTemplateMap, template: SizeTemplate): SizeTemplateMap {
  return { ...map, [template.name]: template };
}

export function removeSizeTemplate(map: SizeTemplateMap, name: string): SizeTemplateMap {
  const next = { ...map };
  delete next[name];
  return next;
}

export function sizeTemplatesFor(map: SizeTemplateMap, path: string): SizeTemplate[] {
  return Object.values(map)
    .filter((template) => template.path === path)
    .sort((a, b) => a.name.localeCompare(b.name));
}

export function sizeSummary(template: SizeTemplate): string {
  return `${Object.keys(template.widths).length} 列宽 · 行高 ${template.height === null ? "自动" : `${template.height}px`}`;
}
