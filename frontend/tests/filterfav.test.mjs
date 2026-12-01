// Filter favourites: round-trip, per-sheet listing, labels and removal.
import test from "node:test";
import assert from "node:assert/strict";
import {
  FILTER_FAV_V1,
  favCountLabel,
  favEmptyHint,
  favLabel,
  filterFavsFor,
  parseFilterFavs,
  removeFilterFav,
  renameFilterFav,
  renameFavNotice,
  saveFilterFav,
} from "../src/lib/filterfav.ts";

test("favourites round-trip and stay per sheet", () => {
  const fav = { name: "CDMX 大单", path: "orders.csv", clauses: ["city=CDMX", "amount>1000"], mode: "all" };
  const map = saveFilterFav(parseFilterFavs(null), fav);
  const back = parseFilterFavs(JSON.stringify(map));
  assert.deepEqual(back["CDMX 大单"], fav);
  assert.equal(filterFavsFor(back, "big.csv").length, 0);
  assert.equal(removeFilterFav(back, "CDMX 大单")["CDMX 大单"], undefined);
  assert.equal(parseFilterFavs("junk")["x"], undefined);
  assert.equal(FILTER_FAV_V1, "csvx.filterfav.v1");
  assert.equal(favLabel(fav), "2 条 · 全部");
});

test("filter favourites empty state explains how to save", () => {
  assert.match(favEmptyHint(), /收藏当前筛选/);
  assert.match(favEmptyHint(), /不影响排序/);
  assert.equal(favEmptyHint().length > 0, true);
});

test("filter favourite count label matches entries", () => {
  assert.equal(favCountLabel(2), "收藏 2 条");
  assert.equal(favCountLabel(0), "收藏 0 条");
});

test("filter favourite rename keeps clauses", () => {
  const map = { a: { name: "a", path: "orders.csv", clauses: ["city=CDMX"], mode: "all" } };
  const next = renameFilterFav(map, "a", " b ");
  assert.equal(next.a, undefined);
  assert.deepEqual(next.b.clauses, ["city=CDMX"]);
  assert.equal(renameFavNotice("a", "b"), "已将筛选收藏「a」改名为「b」");
});
