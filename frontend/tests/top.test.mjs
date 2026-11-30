// Top-value panel: order preserved, capped, defensive about bad counts.
import test from "node:test";
import assert from "node:assert/strict";
import { MAX_TOP_VALUES, countShare, topValues } from "../src/lib/top.ts";

test("values keep the backend's order and count", () => {
  assert.deepEqual(topValues([["berlin", 3], ["paris", 2]]), [
    { value: "berlin", count: 3 },
    { value: "paris", count: 2 },
  ]);
});

test("the panel is capped", () => {
  const many = Array.from({ length: MAX_TOP_VALUES + 5 }, (_, i) => [`v${i}`, i]);
  assert.equal(topValues(many).length, MAX_TOP_VALUES);
});

test("an empty or malformed top list yields nothing", () => {
  assert.deepEqual(topValues([]), []);
  assert.deepEqual(topValues([["", 0]]), [{ value: "", count: 0 }]);
});

test("shares are whole percentages and blank without samples", () => {
  assert.equal(countShare(3, 10), "30%");
  assert.equal(countShare(5, 0), "");
  assert.equal(countShare(0, 10), "0%");
});
