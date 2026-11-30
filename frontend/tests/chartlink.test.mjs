// Chart highlight: exact category match on the named column, no filter change.
import test from "node:test";
import assert from "node:assert/strict";
import { clearHighlightMessage, highlightMessage, rowMatches } from "../src/lib/chartlink.ts";

test("rowMatches only compares the picked column and value", () => {
  const columns = ["id", "city", "amount"];
  assert.equal(rowMatches(["1", "Puebla", "20"], columns, { column: "city", value: "Puebla" }), true);
  assert.equal(rowMatches(["2", "CDMX", "30"], columns, { column: "city", value: "Puebla" }), false);
  assert.equal(rowMatches(["3", "Puebla", "20"], columns, { column: "missing", value: "Puebla" }), false);
});

test("messages state the count and that filters are untouched", () => {
  assert.match(highlightMessage({ column: "city", value: "Puebla", matched: 625000 }), /625,000/);
  assert.match(highlightMessage({ column: "city", value: "Puebla", matched: 3 }), /筛选条件未变/);
  assert.equal(clearHighlightMessage(), "已清除图表高亮");
});
