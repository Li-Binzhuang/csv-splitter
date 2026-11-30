// Filter favourites: round-trip, per-sheet listing, labels and removal.
import test from "node:test";
import assert from "node:assert/strict";
import {
  FILTER_FAV_V1,
  favLabel,
  filterFavsFor,
  parseFilterFavs,
  removeFilterFav,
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
