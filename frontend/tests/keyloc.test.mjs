// Key jump helpers: input parsing and the notice for found/short keys.
import test from "node:test";
import assert from "node:assert/strict";
import { locateResult, parseKeyInput } from "../src/lib/keyloc.ts";

test("bare numbers become base keys, other shapes are rejected", () => {
  assert.equal(parseKeyInput("b:12"), "b:12");
  assert.equal(parseKeyInput("v:3"), "v:3");
  assert.equal(parseKeyInput(" 42 "), "b:42");
  assert.equal(parseKeyInput("b:12 extra"), null);
  assert.equal(parseKeyInput("city"), null);
  assert.equal(parseKeyInput(""), null);
});

test("a found key reports a 0-based row and the 1-based message", () => {
  const located = { columns: ["name"], rowKeys: ["b:3"], rowNumbers: [4], rows: [["alpha"]], missing: [] };
  const result = locateResult(located, "b:3");
  assert.equal(result.kind, "found");
  assert.equal(result.row, 3);
  assert.equal(result.message, "b:3 is at row 4 now");
});

test("a missing key says so instead of jumping", () => {
  const located = { columns: [], rowKeys: [], rowNumbers: [], rows: [], missing: ["b:9"] };
  const result = locateResult(located, "b:9");
  assert.equal(result.kind, "missing");
  assert.match(result.message, /not in this sheet/);
});
