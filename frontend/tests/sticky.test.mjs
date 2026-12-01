// Sticky header contract: the CSS must pin the header row and the row-number
// gutter on both axes, otherwise scrolling loses the column/row identity.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const css = readFileSync(
  join(dirname(fileURLToPath(import.meta.url)), "..", "src", "styles.css"),
  "utf8",
);

function ruleBlock(selector) {
  const at = css.indexOf(selector);
  assert.notEqual(at, -1, );
  const start = css.indexOf("{", at);
  const end = css.indexOf("}", start);
  return css.slice(start, end);
}

test("the header row sticks to the top", () => {
  const block = ruleBlock(".grid thead th");
  assert.match(block, /position:\s*sticky/);
  assert.match(block, /top:\s*0/);
});

test("frozen column headers sit above the scrolling header", () => {
  const block = ruleBlock(".grid thead th.frozen");
  assert.match(block, /z-index:\s*3/);
});

test("the row-number gutter sticks to both axes", () => {
  const gutter = css.slice(css.indexOf(".grid th.row-number,\n.grid td.row-number {\n  min-width"));
  const block = gutter.slice(gutter.indexOf("{"), gutter.indexOf("}"));
  assert.match(block, /min-width:\s*56px/);
  const sticky = gutter.slice(gutter.indexOf("position: sticky"), gutter.indexOf("position: sticky") + 160);
  assert.match(sticky, /left:\s*0/);
  const corner = ruleBlock(".grid thead th.row-number");
  assert.match(corner, /z-index:\s*4/);
});

test("print rules drop the chrome and unstick the header", () => {
  const at = css.indexOf("@media print");
  assert.notEqual(at, -1, "missing the print block");
  const block = css.slice(at, at + 900);
  assert.match(block, /\.menubar-row/);
  assert.match(block, /\.quick-tools/);
  assert.match(block, /display:\s*none/);
  assert.match(block, /\.grid thead th/);
  assert.match(block, /position:\s*static/);
});
