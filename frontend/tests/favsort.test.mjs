// Favourites sort by name in both directions.
import test from "node:test";
import assert from "node:assert/strict";
import { sortButtonLabel, sortFavs, sortSummary } from "../src/lib/favsort.ts";

test("sort saved sets by name", () => {
  const favs = [
    { name: "B", path: "orders.csv", clauses: ["a=1"], mode: "all" },
    { name: "A", path: "orders.csv", clauses: ["b=2"], mode: "any" },
    { name: "C", path: "orders.csv", clauses: ["c=3"], mode: "all" },
  ];
  assert.deepEqual(sortFavs(favs, "az").map((f) => f.name), ["A", "B", "C"]);
  assert.deepEqual(sortFavs(favs, "za").map((f) => f.name), ["C", "B", "A"]);
  assert.match(sortButtonLabel("az"), /A→Z/);
  assert.match(sortSummary("za"), /降序/);
});
