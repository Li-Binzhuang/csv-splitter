// Clipboard text for a saved filter set.
import test from "node:test";
import assert from "node:assert/strict";
import { favClipboardNotice, favClipboardText, favClipboardTitle } from "../src/lib/favclipboard.ts";

test("clipboard text lists clauses one per line", () => {
  const fav = { name: "A", path: "orders.csv", clauses: ["city=CDMX", "amount>=1000"], mode: "all" };
  assert.equal(favClipboardText(fav), "city=CDMX\namount>=1000");
  assert.equal(favClipboardNotice(fav), "已复制 2 条条件：A");
  assert.equal(favClipboardNotice(fav, "orders.csv"), "已复制 2 条条件：A（orders.csv）");
});

test("copy button title names count and clauses", () => {
  const fav = { name: "A", path: "orders.csv", clauses: ["city=CDMX", "amount>=1000"], mode: "all" };
  assert.equal(favClipboardTitle(fav), "复制 2 条条件：city=CDMX · amount>=1000");
});
