// Column styles: palette safety, default dropping and per-sheet lookup.
import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_STYLE,
  normalizeStyle,
  setStyle,
  styleFor,
  styleLabel,
} from "../src/lib/columnstyle.ts";

test("unknown alignments and colours fall back to the default style", () => {
  assert.deepEqual(normalizeStyle({ align: "justify", bold: "yes", color: "red" }), DEFAULT_STYLE);
  assert.deepEqual(normalizeStyle(null), DEFAULT_STYLE);
  assert.equal(normalizeStyle({ color: "#c0392b" }).color, "#c0392b");
});

test("a style equal to the default is not stored", () => {
  let store = setStyle({}, "big.csv", "amount", { align: "right", bold: true, color: "" });
  assert.equal(styleFor(store, "big.csv", "amount").align, "right");
  store = setStyle(store, "big.csv", "amount", { align: "left", bold: false, color: "" });
  assert.equal(styleFor(store, "big.csv", "amount").align, "left");
  assert.equal(store["big.csv"]["amount"], undefined);
});

test("styles are per sheet and labelled for the menu", () => {
  const store = setStyle({}, "big.csv", "amount", { align: "right", bold: true, color: "#1f6feb" });
  assert.equal(styleFor(store, "orders.csv", "amount").align, "left");
  assert.equal(styleLabel(styleFor(store, "big.csv", "amount")), "右对齐 · 加粗 · 彩色");
  assert.equal(styleLabel(DEFAULT_STYLE), "默认");
});
