// Column overview labels: sampled vs exact, empty share, name filter.
import test from "node:test";
import assert from "node:assert/strict";
import {
  distinctLabel,
  emptyLabel,
  filterColumns,
  kindLabel,
  topLabel,
} from "../src/lib/columnview.ts";

const sampled = {
  name: "id",
  kind: "number",
  empty: 0,
  distinct: 48648,
  sampled: 50000,
  exact: false,
  top: [["1", 3], ["2", 2], ["3", 1]],
};

test("sampled distinct never pretends to be the whole column", () => {
  assert.equal(distinctLabel(sampled), "48,648 / 50,000 sampled");
  assert.equal(distinctLabel({ ...sampled, exact: true }), "48,648 distinct");
  assert.equal(distinctLabel({ ...sampled, exact: true, truncated: true }), "≥48,648 distinct (capped)");
});

test("empty is either none or a count with a share", () => {
  assert.equal(emptyLabel(sampled, 50000), "none");
  assert.equal(emptyLabel({ ...sampled, empty: 1234 }, 100000), "1,234 (1.2%)");
});

test("kinds default to text and top values stay short", () => {
  assert.equal(kindLabel(undefined), "text");
  assert.equal(kindLabel("number"), "number");
  assert.equal(topLabel(sampled), "1×3 · 2×2");
});

test("the name filter ignores case and an empty query keeps all", () => {
  const rows = [sampled, { ...sampled, name: "City" }];
  assert.equal(filterColumns(rows, "").length, 2);
  assert.equal(filterColumns(rows, "CIT").length, 1);
});
