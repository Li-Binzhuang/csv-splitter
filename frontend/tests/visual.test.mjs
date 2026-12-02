// Visual grammar: sort keys and readable clause previews, no typed expressions.
import test from "node:test";
import assert from "node:assert/strict";
import {
  clausePreview,
  operatorOptions,
  sortKeysFrom,
  sortOrder,
  sortSummary,
  withSortKey,
  withoutSortKey,
} from "../src/lib/visual.ts";

test("sort keys round-trip through the backend order string", () => {
  const keys = [
    { column: "amount", dir: "desc" },
    { column: "city", dir: "asc" },
  ];
  assert.equal(sortOrder(keys), "amount:desc,city:asc");
  assert.deepEqual(sortKeysFrom("amount:desc,city:asc"), keys);
  assert.deepEqual(sortKeysFrom(""), []);
});

test("adding a key replaces that column and keeps the others", () => {
  const keys = withSortKey([{ column: "city", dir: "asc" }], { column: "amount", dir: "desc" });
  assert.deepEqual(keys, [
    { column: "city", dir: "asc" },
    { column: "amount", dir: "desc" },
  ]);
  assert.deepEqual(withSortKey(keys, { column: "city", dir: "desc" })[0].dir, "desc");
  assert.deepEqual(withoutSortKey(keys, "city"), [{ column: "amount", dir: "desc" }]);
});

test("summaries and previews are plain language", () => {
  assert.equal(sortSummary([]), "还没有排序");
  assert.equal(sortSummary([{ column: "amount", dir: "desc" }]), "amount 降序");
  const ops = operatorOptions("number");
  const ge = ops.find((op) => op.token === ">=");
  assert.equal(clausePreview("amount", ge, "1000"), "amount ≥ 1000");
  const contains = operatorOptions("text").find((op) => op.token === "~");
  assert.equal(clausePreview("city", contains, "ber"), "city contains ber");
});

test("sort directions and multiple keys read as words", async () => {
  const { sortDirLabel, sortSummary, sortOrder, sortKeysFrom } = await import("../src/lib/visual.ts");
  assert.equal(sortDirLabel("asc"), "升序");
  assert.equal(sortDirLabel("desc"), "降序");
  assert.equal(
    sortSummary([
      { column: "city", dir: "desc" },
      { column: "amount", dir: "asc" },
    ]),
    "city 降序，amount 升序",
  );
  // Round trip: the words never reach the wire, the tokens do.
  const keys = sortKeysFrom("city:desc,amount:asc");
  assert.equal(sortOrder(keys), "city:desc,amount:asc");
});
