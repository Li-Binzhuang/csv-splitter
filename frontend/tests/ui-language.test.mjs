// The interface is Chinese; stray English in a dialog reads as "this part is not for me".
//
// This is a static check over the components: JSX text nodes and placeholders must not be
// plain English sentences. Technical tokens (CSV, GBK, xlsx, A4, Ctrl…) stay, because they
// are the real names of things and translating them would confuse more than help.
import test from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const ALLOWED = new Set([
  "csv", "tsv", "gbk", "utf-8", "json", "ndjson", "xlsx", "png", "zip", "api", "http", "https",
  "ctrl", "esc", "tab", "enter", "shift", "alt", "cmd", "fn", "fx", "id", "a4", "letter",
  "sql", "duckdb", "parquet", "excel", "csvx", "row", "b3", "a42", "lookup", "preview",
]);

function isSentence(text) {
  // Code fragments leak through a regex scan (`loadGrid());`); they are not UI text.
  if (/[(){}\[\]=;<>$]|=>|\?/.test(text)) return false;
  const words = text.match(/[A-Za-z][A-Za-z'-]*/g) ?? [];
  if (words.length < 2) return false;
  // Mixed text is fine when the Chinese carries it — but "ROWS（拖入）" still shouts at
  // the reader in a second language, so uppercase labels are flagged too.
  if (/[\u4e00-\u9fff]/.test(text)) {
    return /\b[A-Za-z]{3,}\b/.test(text.replace(/[\u4e00-\u9fff]/g, "")) && /（|）/u.test(text) && !/\b(CSV|TSV|GBK|JSON|NDJSON|XLSX|PNG|ZIP|API|HTTP|SQL|UTF|CTRL|ESC|TAB|ENTER|SHIFT|F[0-9]{1,2})\b/.test(text);
  }
  return words.some((word) => !ALLOWED.has(word.toLowerCase()));
}

test("dialogs do not show plain English sentences", () => {
  const dir = new URL("../src/components/", import.meta.url).pathname;
  const offenders = [];
  for (const name of readdirSync(dir).filter((file) => file.endsWith(".tsx"))) {
    const body = readFileSync(join(dir, name), "utf8");
    for (const match of body.matchAll(/>\s*([A-Za-z][^<>{}]{2,60}?)\s*</g)) {
      if (isSentence(match[1].trim())) offenders.push(`${name}: ${match[1].trim()}`);
    }
    for (const match of body.matchAll(/placeholder="([^"]+)"/g)) {
      if (isSentence(match[1].trim())) offenders.push(`${name}: placeholder ${match[1].trim()}`);
    }
  }
  assert.deepEqual(offenders, [], offenders.join("\n"));
});
