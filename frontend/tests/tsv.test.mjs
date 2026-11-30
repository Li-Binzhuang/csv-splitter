// Clipboard TSV: tabs/newlines neutralized, header always first line.
import test from "node:test";
import assert from "node:assert/strict";
import { cellText, selectionTsv } from "../src/lib/tsv.ts";

test("header comes first, then one line per row", () => {
  assert.equal(selectionTsv(["a", "b"], [["1", "2"], ["3", "4"]]), "a\tb\n1\t2\n3\t4");
});

test("missing cells stay empty instead of becoming undefined", () => {
  assert.equal(selectionTsv(["a", "b"], [["1", undefined]]), "a\tb\n1\t");
  assert.equal(cellText(undefined), "");
});

test("tabs and newlines inside values are neutralized", () => {
  assert.equal(cellText("x\ty"), "x y");
  assert.equal(cellText("line1\nline2"), "line1 line2");
  assert.equal(selectionTsv(["a"], [["x\ty"]]), "a\nx y");
});

test("a header-only selection is still valid TSV", () => {
  assert.equal(selectionTsv(["a", "b"], []), "a\tb");
});
