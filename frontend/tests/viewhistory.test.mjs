// View history: dedupe, cap, empty-view ignore and Chinese labels.
import test from "node:test";
import assert from "node:assert/strict";
import { HISTORY_LIMIT, pushView, sameView, viewLabel } from "../src/lib/viewhistory.ts";

test("a new view goes to the front and duplicates move up", () => {
  const a = { where: "city=Puebla", order: "" };
  const b = { where: "amount>=500", order: "amount:desc" };
  assert.deepEqual(pushView([a], b), [b, a]);
  assert.deepEqual(pushView([a, b], a), [a, b], "re-selecting a keeps it on top");
});

test("history is capped and the empty view is ignored", () => {
  const entries = Array.from({ length: HISTORY_LIMIT }, (_, index) => ({
    where: `x=${index}`,
    order: "",
  }));
  assert.equal(pushView(entries, { where: "y=1", order: "" }).length, HISTORY_LIMIT);
  assert.deepEqual(pushView(entries, { where: "", order: "" }), entries);
  assert.equal(HISTORY_LIMIT, 5);
});

test("labels read like sentences", () => {
  assert.equal(viewLabel({ where: "city=Puebla", order: "amount:desc" }), "city 等于 Puebla · 排序 amount 降序");
  assert.equal(viewLabel({ where: "", order: "" }), "全部行");
  assert.ok(sameView({ where: "a", order: "" }, { where: "a", order: "" }));
  assert.equal(sameView({ where: "a", order: "" }, { where: "b", order: "" }), false);
});
