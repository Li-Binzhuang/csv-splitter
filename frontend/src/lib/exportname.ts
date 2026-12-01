// Download filename templates. Variables are filled from local facts; the
// extension is appended once and forbidden path characters are removed.

export const EXPORT_NAME_KEY = "csvx.exportname.v1";
export const DEFAULT_TEMPLATE = "{sheet}";

export interface NameContext {
  sheet: string;
  date: string;
  time: string;
  rows?: number;
  ext: string;
}

export function sheetStem(path: string): string {
  return (path.split("/").pop() ?? "sheet").replace(/\.[^.]+$/, "") || "sheet";
}

export function sanitizeFilename(name: string): string {
  return name
    .replace(/[\\/:*?"<>|]/g, "-")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, 180) || "sheet";
}

export function resolveTemplate(template: string, context: NameContext): string {
  const raw = template.trim() === "" ? DEFAULT_TEMPLATE : template;
  const filled = raw
    .replace(/\{sheet\}/g, context.sheet)
    .replace(/\{date\}/g, context.date)
    .replace(/\{time\}/g, context.time.replace(/:/g, "-"))
    .replace(/\{rows\}/g, String(context.rows ?? 0));
  const withoutExt = filled.replace(new RegExp(`\\.${context.ext}$`, "i"), "");
  return sanitizeFilename(`${withoutExt}.${context.ext}`);
}

export function templatePreview(template: string, sheet: string, ext = "csv"): string {
  const now = new Date();
  const date = now.toISOString().slice(0, 10);
  const time = now.toTimeString().slice(0, 8);
  return resolveTemplate(template, { sheet, date, time, ext });
}
