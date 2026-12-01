// Filter-set export/import round-trip and merge behavior.
import test from "node:test";
import assert from "node:assert/strict";
import { importNotice, mergeFavs, parseFavsJson, serializeFavs } from "../src/lib/favport.ts";

test("filter favourites round-trip as JSON", () => {
  const favs = [
    { name: "A", path: "orders.csv", clauses: ["city=CDMX"], mode: "all" },
    { name: "B", path: "orders.csv", clauses: ["amount>=1000"], mode: "any" },
  ];
  const json = serializeFavs(favs);
  const parsed = parseFavsJson(json, "big.csv");
  assert.equal(parsed.length, 2);
  assert.equal(parsed[0].path, "big.csv");
  assert.deepEqual(parsed[1].clauses, ["amount>=1000"]);
  const merged = mergeFavs({}, parsed);
  assert.equal(merged.added, 2);
  const again = mergeFavs(merged.map, parsed);
  assert.equal(again.added, 0);
  assert.equal(again.skipped, 2);
  assert.match(importNotice(2, 0), /已导入 2 条/);
  assert.equal(parseFavsJson("not json", "x").length, 0);
});
