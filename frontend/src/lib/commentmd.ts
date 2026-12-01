// Markdown export for the cell-note list. Notes are browser-local; this only
// formats them, one table row per note.

import { parseAddress } from "./grid.ts";
import type { CommentEntry } from "./commentlist.ts";

export function commentMdName(path: string): string {
  const stem = (path.split("/").pop() ?? "sheet").replace(/\.[^.]+$/, "") || "sheet";
  return `${stem}-comments.md`;
}

function cell(value: string): string {
  return value.replace(/\|/g, "\\|").replace(/\r?\n/g, "<br>");
}

export function buildCommentMarkdown(
  entries: readonly CommentEntry[],
  columns: readonly string[],
): string {
  const lines = ["| 地址 | 列 | 行号 | 批注 |", "| --- | --- | --- | --- |"];
  for (const entry of entries) {
    const column = columns[entry.col] ?? "";
    const row = parseAddress(entry.address)?.row;
    lines.push(
      `| ${cell(entry.address)} | ${cell(column)} | ${row === undefined ? "" : row + 2} | ${cell(entry.text)} |`,
    );
  }
  return lines.join("\n");
}

export function commentMdSummary(count: number): string {
  return `${count} 条批注`;
}
