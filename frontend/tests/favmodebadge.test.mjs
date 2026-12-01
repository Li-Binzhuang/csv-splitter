// Mode badge for saved filter sets.
import test from "node:test";
import assert from "node:assert/strict";
import { favModeBadge, favModeBadges } from "../src/lib/favmodebadge.ts";

test("mode badge reflects all/any", () => {
  const favs = [
    { name: "A", path: "orders.csv", clauses: ["a=1"], mode: "all" },
    { name: "B", path: "orders.csv", clauses: ["a=1"], mode: "any" },
  ];
  assert.equal(favModeBadge(favs[0]), "全部条件");
  assert.equal(favModeBadge(favs[1]), "任一条件");
  assert.deepEqual(favModeBadges(favs), ["全部条件", "任一条件"]);
});
