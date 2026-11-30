// Selection CSV: header plus one line per selected row, escaping and name.
import test from "node:test";
import assert from "node:assert/strict";
import { buildSelectionCsv, selectionCsvName } from "../src/lib/selectioncsv.ts";

test("selection csv keeps one line per selected row", () => {
  const csv = buildSelectionCsv(["id", "note"], [["1", "a, b"], ["2", 'q"z']]);
  const lines = csv.split("\r\n");
  assert.equal(lines.length, 3);
  assert.equal(lines[0], "id,note");
  assert.equal(lines[1], '1,"a, b"');
  assert.equal(lines[2], '2,"q""z"');
  assert.equal(selectionCsvName("data/orders.csv"), "orders-selected.csv");
});
