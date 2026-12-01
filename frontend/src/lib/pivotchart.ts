// Pivot result → chart: the summary table already carries one row per category, so
// the picture is a faithful bar chart of those numbers. The SVG is built as a
// string (no DOM in the pure layer) and rasterised by the existing PNG exporter.

import { chartPngName, scaleSize, type PixelSize } from "./chartexport.ts";

export const PIVOT_CHART_SIZE: PixelSize = { width: 620, height: 260 };

export interface PivotPoint {
  label: string;
  value: number;
}

/** A number the table can draw: plain integers/decimals, no thousands separators. */
export function numericCell(text: string): number | null {
  const raw = text.trim().replace(/,/g, "");
  if (raw === "") return null;
  const value = Number(raw);
  return Number.isFinite(value) ? value : null;
}

/**
 * One point per result row: the first column is the label, the last column that
 * parses as a number is the value. Rows without a number are skipped — a bar of
 * unknown height would be a lie.
 */
export function pivotChartPoints(
  columns: readonly string[],
  rows: readonly (readonly string[])[],
): PivotPoint[] {
  if (columns.length === 0) return [];
  const points: PivotPoint[] = [];
  for (const row of rows) {
    let value: number | null = null;
    for (let index = row.length - 1; index >= 1; index -= 1) {
      const candidate = numericCell(row[index] ?? "");
      if (candidate !== null) {
        value = candidate;
        break;
      }
    }
    if (value === null) continue;
    points.push({ label: (row[0] ?? "").trim(), value });
  }
  return points;
}

function escapeXml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

/** "12,340" belongs in a label; bar heights keep raw numbers. */
export function pointLabel(value: number): string {
  return Number.isInteger(value) ? value.toLocaleString() : value.toFixed(2);
}

/**
 * The SVG the exporter rasterises: one bar per point, the canvas size the file
 * reports, and `data-bars` so a test can count without parsing geometry.
 */
export function pivotChartSvg(
  points: readonly PivotPoint[],
  options: { title?: string; size?: PixelSize } = {},
): string {
  const { width, height } = options.size ?? PIVOT_CHART_SIZE;
  const title = (options.title ?? "").trim();
  const left = 52;
  const right = 12;
  const top = title === "" ? 16 : 36;
  const bottom = 46;
  const plotW = width - left - right;
  const plotH = height - top - bottom;
  const max = Math.max(1, ...points.map((point) => Math.abs(point.value)));
  const slot = points.length === 0 ? plotW : plotW / points.length;
  const barWidth = Math.max(3, Math.min(48, slot * 0.6));

  const bars = points
    .map((point, index) => {
      const barHeight = (Math.abs(point.value) / max) * plotH;
      const x = left + index * slot + (slot - barWidth) / 2;
      const y = top + plotH - barHeight;
      const label = escapeXml(point.label.length > 12 ? `${point.label.slice(0, 11)}…` : point.label);
      return [
        `<rect x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${barWidth.toFixed(1)}" height="${barHeight.toFixed(1)}" fill="#2f6fed"/>`,
        `<text x="${(x + barWidth / 2).toFixed(1)}" y="${(y - 4).toFixed(1)}" text-anchor="middle" font-size="9" fill="#444">${escapeXml(pointLabel(point.value))}</text>`,
        `<text x="${(x + barWidth / 2).toFixed(1)}" y="${height - 26}" text-anchor="middle" font-size="9" fill="#666">${label}</text>`,
      ].join("");
    })
    .join("");

  return [
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" data-bars="${points.length}">`,
    `<rect width="${width}" height="${height}" fill="#ffffff"/>`,
    title === "" ? "" : `<text x="${width / 2}" y="20" text-anchor="middle" font-size="13" font-weight="600" fill="#222">${escapeXml(title)}</text>`,
    `<line x1="${left}" y1="${top + plotH}" x2="${left + plotW}" y2="${top + plotH}" stroke="#888"/>`,
    `<line x1="${left}" y1="${top}" x2="${left}" y2="${top + plotH}" stroke="#888"/>`,
    bars,
    "</svg>",
  ].join("");
}

/** File name through the same template every export uses. */
export function pivotChartName(path: string, title: string): string {
  return chartPngName(path, title);
}

/** "1240×520" — the pixels the PNG will actually have. */
export function pivotChartPixelLabel(size: PixelSize = PIVOT_CHART_SIZE, scale = 2): string {
  const target = scaleSize(size, scale);
  return `${target.width}×${target.height}`;
}
