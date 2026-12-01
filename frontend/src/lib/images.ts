// Image-column detection and thumbnail counts. Only http(s)/data:image URLs
// with a common image extension are rendered; every other value stays text.

export const IMAGE_COLUMN_KEY = "csvx.imagecolumn.v1";

const IMAGE_EXT = /\.(png|jpg|jpeg|gif|webp|svg|bmp|avif)(?:$|[?#])/i;

export function isImageUrl(value: string): boolean {
  const text = value.trim();
  if (/^data:image\/(png|jpeg|gif|webp|svg\+xml);base64,/i.test(text)) return true;
  if (!/^https?:\/\//i.test(text)) return false;
  return IMAGE_EXT.test(text);
}

export function imageCount(values: readonly string[]): number {
  return values.filter((value) => isImageUrl(value)).length;
}

export function imageSummary(column: string, count: number): string {
  return column === "" ? "未启用图片列" : `图片列 ${column} · ${count} 个缩略图`;
}

export function parseImageColumns(raw: string | null): Record<string, string> {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (typeof value !== "object" || value === null) return {};
    const out: Record<string, string> = {};
    for (const [path, column] of Object.entries(value)) {
      if (typeof column === "string") out[path] = column;
    }
    return out;
  } catch {
    return {};
  }
}
