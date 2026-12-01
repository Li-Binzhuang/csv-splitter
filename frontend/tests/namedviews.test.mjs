// Named views: upsert/replace, delete, lookup and name cleaning.
import test from "node:test";
import assert from "node:assert/strict";
import {
  canSaveName,
  cleanName,
  findNamed,
  nameHint,
  removeNamed,
  upsertNamed,
} from "../src/lib/namedviews.ts";

test("a new name goes to the front and an existing name is replaced", () => {
  let map = upsertNamed({}, "big.csv", { name: "Puebla", where: "city=Puebla", order: "" });
  map = upsertNamed(map, "big.csv", { name: "Big", where: "amount>=500", order: "" });
  assert.equal(map["big.csv"][0].name, "Big");
  map = upsertNamed(map, "big.csv", { name: "Puebla", where: "city=Puebla", order: "amount:desc" });
  assert.equal(map["big.csv"].length, 2);
  assert.equal(findNamed(map, "big.csv", "Puebla")?.order, "amount:desc");
  assert.equal(map["big.csv"][0].name, "Puebla");
});

test("removing a name leaves the others and blank names are refused", () => {
  let map = upsertNamed({}, "big.csv", { name: "A", where: "x=1", order: "" });
  map = upsertNamed(map, "big.csv", { name: "B", where: "", order: "city:asc" });
  map = removeNamed(map, "big.csv", "A");
  assert.equal(map["big.csv"].length, 1);
  assert.equal(findNamed(map, "big.csv", "B")?.name, "B");
  assert.equal(upsertNamed(map, "big.csv", { name: "   ", where: "", order: "" }), map);
});

test("names are trimmed, collapsed and capped", () => {
  assert.equal(cleanName("  我的   视图 "), "我的 视图");
  assert.equal(cleanName("x".repeat(30)).length, 20);
  assert.equal(cleanName(""), "");
});

test("named-view name hint warns before overwrite", () => {
  assert.equal(nameHint("  ", ["a"]), "名称不能为空");
  assert.equal(nameHint(" Puebla 大额 ", ["Puebla 大额"]), "同名视图「Puebla 大额」将覆盖");
  assert.equal(nameHint("新视图", ["a"]), "将保存为「新视图」");
  assert.equal(canSaveName("  "), false);
  assert.equal(canSaveName("x"), true);
});
