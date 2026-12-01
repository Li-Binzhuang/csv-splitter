// Favourites name search narrows the list.
import test from "node:test";
import assert from "node:assert/strict";
import { searchFavs, searchSummary } from "../src/lib/favsearch.ts";

test("name search filters saved sets", () => {
  const favs = [
    { name: "orders", path: "orders.csv", clauses: ["a=1"], mode: "all" },
    { name: "Cities", path: "orders.csv", clauses: ["b=2"], mode: "any" },
    { name: "top amounts", path: "orders.csv", clauses: ["c=3"], mode: "all" },
  ];
  assert.equal(searchFavs(favs, "ORD").length, 1);
  assert.equal(searchFavs(favs, "i").length, 1);
  assert.equal(searchFavs(favs, "  ").length, 3);
  assert.equal(searchSummary(1, 3, "ord"), "匹配 1 / 3 条");
  assert.equal(searchSummary(3, 3, ""), "3 条收藏");
});
