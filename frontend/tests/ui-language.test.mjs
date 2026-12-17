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
  // `/report` 的四个小节名是后端口令，不是英文句子：翻译它们等于把 API 拆掉。
  "summary", "columns", "rows", "quality", "groups", "chart", "compare", "datecounts",
  // 压缩格式名就是它们自己的名字（界面上写成 `gzip（gz）`），翻译反而认不出来。
  "gzip", "zstd", "gz", "zst",
]);

/** Key combos are names, not words: drop them before judging the text. */
function withoutKeyCombos(text) {
  return text.replace(/\b(Ctrl|Cmd|Shift|Alt|Fn)\+[A-Za-z0-9]+\b/g, "");
}

function isSentence(text) {
  // Code fragments leak through a regex scan (`loadGrid());`); they are not UI text.
  if (/[(){}\[\]=<>$]|=>|\?/.test(text)) return false;
  const cleaned = withoutKeyCombos(text);
  const words = cleaned.match(/[A-Za-z][A-Za-z'-]*/g) ?? [];
  if (words.length < 2) return false;
  // Mixed text is fine when the Chinese carries it — but "ROWS（拖入）" still shouts at
  // the reader in a second language, so uppercase labels are flagged too.
  if (/[\u4e00-\u9fff]/.test(text)) {
    return /\b[A-Za-z]{3,}\b/.test(text.replace(/[\u4e00-\u9fff]/g, "")) && /（|）/u.test(text) && !/\b(CSV|TSV|GBK|JSON|NDJSON|XLSX|PNG|ZIP|API|HTTP|SQL|UTF|CTRL|ESC|TAB|ENTER|SHIFT|GZIP|ZSTD|F[0-9]{1,2})\b/.test(text);
  }
  return words.some((word) => !ALLOWED.has(word.toLowerCase()));
}

function tsxFiles(dir) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) out.push(...tsxFiles(join(dir, entry.name)));
    else if (entry.name.endsWith(".tsx")) out.push(join(dir, entry.name));
  }
  return out;
}

test("no screen shows plain English sentences", () => {
  // Every .tsx under src/, not just the dialogs: the shell and the drawers were the
  // places this check forgot about.
  const root = new URL("../src/", import.meta.url).pathname;
  const offenders = [];
  for (const file of tsxFiles(root)) {
    const name = file.slice(root.length);
    const body = readFileSync(file, "utf8");
    for (const match of body.matchAll(/>\s*([A-Za-z][^<>{}]{2,60}?)\s*</g)) {
      if (isSentence(match[1].trim())) offenders.push(`${name}: ${match[1].trim()}`);
    }
    for (const match of body.matchAll(/placeholder="([^"]+)"/g)) {
      if (isSentence(match[1].trim())) offenders.push(`${name}: placeholder ${match[1].trim()}`);
    }
    // Tooltips and screen-reader labels are read too; they were the last hiding place.
    for (const attr of ["title", "aria-label"]) {
      const pattern = new RegExp(attr + '="([^"]+)"', "g");
      for (const match of body.matchAll(pattern)) {
        if (isSentence(match[1].trim())) offenders.push(`${name}: ${attr} ${match[1].trim()}`);
      }
    }
  }
  assert.deepEqual(offenders, [], offenders.join("\n"));
});

test("template-literal notices are read by users too", () => {
  // `setNotice(`row ${shown}`)` slipped past every earlier rule: it is not JSX text, not a
  // placeholder, not a lib string, and the sentence only exists after interpolation. Any
  // template handed to a notice/busy/label setter must still be Chinese-or-technical.
  const root = new URL("../src/", import.meta.url).pathname;
  const offenders = [];
  for (const file of tsxFiles(root)) {
    const name = file.slice(root.length);
    const body = readFileSync(file, "utf8");
    // Plain string literals too: `setNotice("search matched no rows")` is not a template,
    // and the first version of this rule only looked at backticks.
    for (const match of body.matchAll(/(?:setNotice|setBusy|setError|setHint|afterWrite)\(\s*"((?:[^"\\]|\\.)*)"/g)) {
      const literal = match[1];
      if (/[A-Za-z]{3,}/.test(literal) && !/[\u4e00-\u9fff]/.test(literal) && isSentence(literal.trim())) {
        offenders.push(`${name}: ${literal.trim().slice(0, 60)}`);
      }
    }
    for (const match of body.matchAll(/(?:setNotice|setBusy|setError|setHint|afterWrite)\(\s*`([^`]*)`/g)) {
      const template = match[1].replace(/\$\{[^}]*\}/g, " ");
      if (!/[A-Za-z]/.test(template)) continue;
      if (/[\u4e00-\u9fff]/.test(template)) continue;
      if (isSentence(template.trim())) offenders.push(`${name}: ${match[1].trim().slice(0, 60)}`);
    }
  }
  assert.deepEqual(offenders, [], offenders.join("\n"));
});

test("library notices are not plain English either", () => {
  // `formatError`, "nothing to paste", "row 42 · 7 column(s)" — the strings the libs hand
  // to the UI are read by users just as much as the JSX text is.
  const dir = new URL("../src/lib/", import.meta.url).pathname;
  const offenders = [];
  for (const name of readdirSync(dir).filter((file) => file.endsWith(".ts"))) {
    // Comments quote examples; only real string literals matter here.
    const body = readFileSync(join(dir, name), "utf8")
      .replace(/\/\*[\s\S]*?\*\//g, "")
      .replace(/^\s*\/\/.*$/gm, "");
    for (const match of body.matchAll(/"([A-Za-z][^"]{10,90})"/g)) {
      const text = match[1];
      if (text.startsWith("csvx.") || /^[a-z0-9_.-]+\/[a-z0-9_.-]+$/i.test(text)) continue; // storage keys, MIME types
      // Not UI text: URLs, SQL, CSV headers, and key names like "Ctrl+Shift+F".
      if (/:\/\/|\bSELECT\b|\bORDER BY\b|\bGROUP BY\b|\(\*\)|charset=|^[A-Za-z]+(\+[A-Za-z0-9]+)+$/.test(text)) continue;
      if (/^[a-z_]+(,[a-z_]+)+$/i.test(text)) continue; // column lists
      if (/[\u4e00-\u9fff]/.test(text)) continue;
      const words = text.match(/[A-Za-z][A-Za-z'-]*/g) ?? [];
      if (words.length < 3) continue;
      if (words.some((word) => !ALLOWED.has(word.toLowerCase()))) {
        offenders.push(`${name}: ${text}`);
      }
    }
  }
  assert.deepEqual(offenders, [], offenders.join("\n"));
});

test("single-word English buttons are leaks too", () => {
  // "download {name}" passed every earlier check: one word, no sentence, mixed with a
  // template. Buttons and links that say one English verb are the same bug.
  const words = new Set([
    "download", "preview", "apply", "close", "save", "remove", "cancel", "render",
    "refresh", "reload", "copy", "add", "run", "build", "open", "clear", "reset",
    "keyboard", "shortcuts", "help", "settings", "search", "filter",
    "hide", "show", "exact", "sampled", "profile", "columns",
    "advanced", "simple", "more", "less",
  ]);
  const root = new URL("../src/", import.meta.url).pathname;
  const offenders = [];
  for (const file of tsxFiles(root)) {
    const body = readFileSync(file, "utf8");
    // `search: () => …` is a command id, not a label: skip map entries.
  for (const match of body.matchAll(/>\s*([A-Za-z]+)(?:\s+\{[^}]*\})?\s*</g)) {
      if (words.has(match[1].toLowerCase())) offenders.push(`${file.slice(root.length)}: ${match[1]}`);
    }
  }
  assert.deepEqual(offenders, [], offenders.join("\n"));
});

test("result lines are not English either", () => {
  // These live inside JSX expressions, where the text-node scan cannot see them — and a
  // result line is exactly what a user reads to make a decision.
  const words = ["passed", "failed", "rows", "empty", "unique", "columns", "matches", "sort"];
  const root = new URL("../src/", import.meta.url).pathname;
  const offenders = [];
  for (const file of tsxFiles(root)) {
    const body = readFileSync(file, "utf8");
    for (const line of body.split("\n")) {
      if (/^\s*(import|export)\b/.test(line)) continue;
      if (/^\s*(\/\/|\*|\/\*)/.test(line)) continue;
      if (!line.includes("·") && !line.includes(" {") && !line.includes("{")) continue;
      const quoted = line.match(/"[^"]*"/g) ?? [];
      for (const literal of quoted) {
        const inner = literal.slice(1, -1).trim();
        if (!inner || /^[a-z-]+$/.test(inner) || /^\{[^}]*\}$/.test(inner)) continue;
        const hit = words.find((word) => new RegExp(`\\b${word}\\b`, "i").test(inner));
        if (hit && !/[\u4e00-\u9fff]/.test(inner)) offenders.push(`${file.slice(root.length)}: ${inner}`);
      }
    }
  }
  assert.deepEqual(offenders, [], offenders.join("\n"));
});

// Enum members are wire values ("sum", "count"), not words a reader should see. Every place
// that lists them must go through a label function — this bit us twice (洞察面板, 多表汇总)
// because `<option>{entry}</option>` looks like data, not copy.
test("aggregate enums are rendered through their labels, not raw", async () => {
  const { readdirSync, readFileSync } = await import("node:fs");
  const { join } = await import("node:path");
  const dir = new URL("../src/components/", import.meta.url).pathname;
  const offenders = [];
  for (const entry of readdirSync(dir)) {
    if (!entry.endsWith(".tsx")) continue;
    const body = readFileSync(join(dir, entry), "utf8");
    for (const match of body.matchAll(/AGG_OPS\.map\(\((\w+)\)\s*=>\s*\(([\s\S]*?)\)\)/g)) {
      const [, variable, block] = match;
      const child = block.match(/<option[^>]*>\s*\{([^}]+)\}\s*<\/option>/);
      if (child && !child[1].includes("(")) {
        offenders.push(`${entry}: {${child[1].trim()}} should be a label call, got AGG_OPS member ${variable}`);
      }
    }
  }
  assert.deepEqual(offenders, []);
});

// One English sentence in the middle of a Chinese dialog is worth more than a missing feature: it is
// read exactly where the user is deciding what to do. The formula dialog had four of them.
test("no English sentences are left in dialog copy", async () => {
  const { readdirSync, readFileSync } = await import("node:fs");
  const { join } = await import("node:path");
  const dir = new URL("../src/components/", import.meta.url).pathname;
  const offenders = [];
  // Copy, not code: a sentence that is the whole child of an element (`>Some words here<`), or the
  // value of a placeholder/title attribute. Anything with call syntax, dots or arrows is an
  // expression and is skipped on sight — the previous attempt reported removeEventListener.
  const childText = />\s*([A-Za-z][A-Za-z0-9 ,.'’\-]{14,})\s*</g;
  const attribute = /(?:placeholder|title|aria-label)="([A-Za-z][A-Za-z0-9 ,.'’\-]{14,})"/g;
  const looksLikeCopy = (text) =>
    /[A-Za-z] [A-Za-z]/.test(text) &&
    !/[(){}[\]=>;:!]/.test(text) &&
    !/^(className|style|href|src|on[A-Z])/.test(text);
  for (const entry of readdirSync(dir)) {
    if (!entry.endsWith(".tsx")) continue;
    const body = readFileSync(join(dir, entry), "utf8");
    for (const pattern of [childText, attribute]) {
      for (const match of body.matchAll(pattern)) {
        const text = match[1].trim();
        if (/[\u4e00-\u9fa5]/.test(text)) continue;
        if (!looksLikeCopy(text)) continue;
        // A technical example the user types (summary,columns,quality) is a value, not a sentence.
        if (/^[A-Za-z0-9_,.\- ]+$/.test(text) && !/\s[a-z]{3,}\s/.test(text)) continue;
        offenders.push(`${entry}: ${text.slice(0, 70)}`);
      }
    }
  }
  assert.deepEqual(offenders, []);
});
