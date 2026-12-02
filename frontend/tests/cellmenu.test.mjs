// What a right-click on a cell offers, and when it says no.
import test from "node:test";
import assert from "node:assert/strict";
import { cellMenuItems, filterClauseForValue } from "../src/lib/cellmenu.ts";

test("a filled cell offers all five actions", () => {
  const items = cellMenuItems({ value: "Puebla", column: "city" });
  assert.deepEqual(
    items.map((item) => item.id),
    ["copy-value", "copy-row", "filter-value", "comment", "detail"],
  );
  for (const item of items) assert.equal(item.disabledReason, "", item.id);
  assert.match(items[2].label, /只看 city = Puebla/);
});

test("an empty cell cannot be copied by value or used as a filter", () => {
  const items = cellMenuItems({ value: "  ", column: "city" });
  const byId = new Map(items.map((item) => [item.id, item]));
  assert.match(byId.get("copy-value").disabledReason, /空/);
  assert.match(byId.get("filter-value").disabledReason, /空/);
  // Copying the row, adding a note and opening the detail still make sense.
  assert.equal(byId.get("copy-row").disabledReason, "");
  assert.equal(byId.get("comment").disabledReason, "");
});

test("a long value is clipped in the label, not in the action", () => {
  const long = "a".repeat(60);
  const items = cellMenuItems({ value: long, column: "note" });
  const filter = items.find((item) => item.id === "filter-value");
  assert.ok(filter.label.length < 40, filter.label);
  assert.ok(filter.label.endsWith("…"), filter.label);
});

test("the clause is column=value, and empty cells produce none", () => {
  assert.equal(filterClauseForValue("city", "Puebla"), "city=Puebla");
  assert.equal(filterClauseForValue("city", "  "), null);
  assert.equal(filterClauseForValue("", "Puebla"), null);
});
