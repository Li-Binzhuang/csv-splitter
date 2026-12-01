// Named ranges: creation rules, readable labels, per-sheet storage and the
// manager's row count (one row per stored name).
import test from "node:test";
import assert from "node:assert/strict";
import {
  NAME_MAX,
  NAMES_KEY,
  addName,
  cleanName,
  findName,
  namesFor,
  namesSummary,
  parseNameStore,
  rangeLabel,
  rangeSize,
  removeName,
  validateName,
  withNames,
} from "../src/lib/names.ts";

const rect = (startRow, startCol, endRow, endCol) => ({ startRow, startCol, endRow, endCol });

test("a range reads as A1 or A1:C5", () => {
  assert.equal(rangeLabel(rect(0, 0, 0, 0)), "A1");
  assert.equal(rangeLabel(rect(0, 0, 4, 2)), "A1:C5");
  assert.equal(rangeLabel(rect(9, 25, 9, 26)), "Z10:AA10");
  assert.equal(rangeLabel(rect(4, 2, 0, 0)), "A1:C5", "corners are normalized");
});

test("the cell count covers the whole rectangle", () => {
  assert.equal(rangeSize(rect(0, 0, 0, 0)), 1);
  assert.equal(rangeSize(rect(0, 0, 4, 2)), 15);
  assert.equal(rangeSize(rect(3, 3, 1, 1)), 9);
});

test("names are trimmed, capped and validated in words", () => {
  assert.equal(cleanName("  销售   额  "), "销售 额");
  assert.equal(cleanName("x".repeat(40)).length, NAME_MAX);
  assert.equal(validateName("销售额", []), "");
  assert.equal(validateName("sales_2026", []), "");
  assert.equal(validateName("", []), "名称不能为空");
  assert.equal(validateName("1abc", []), "名称要以字母、下划线或汉字开头");
  assert.equal(validateName("a b", []), "名称只能用字母、数字、下划线或汉字");
  assert.equal(validateName("A1", []), "不能使用单元格地址（如 A1）作为名称");
  assert.equal(validateName("abc", [{ name: "ABC" }]), "这个名称已经用过", "case-insensitive uniqueness");
});

// Acceptance for area NM: the manager shows one row per stored name.
test("the manager shows one row per stored name", () => {
  let store = addName({}, "orders.csv", "一", rect(0, 0, 1, 1)).store;
  store = addName(store, "orders.csv", "二", rect(2, 0, 3, 1)).store;
  store = addName(store, "orders.csv", "三", rect(4, 0, 5, 1)).store;
  assert.equal(namesFor(store, "orders.csv").length, 3);
  assert.equal(namesFor(store, "big.csv").length, 0);
  assert.equal(namesFor(removeName(store, "orders.csv", "二"), "orders.csv").length, 2);
});

test("adding keeps corners ordered and rejects duplicates", () => {
  const result = addName({}, "orders.csv", "反向", rect(9, 4, 2, 1));
  assert.equal(result.error, "");
  const [saved] = namesFor(result.store, "orders.csv");
  assert.deepEqual(
    { startRow: saved.startRow, startCol: saved.startCol, endRow: saved.endRow, endCol: saved.endCol },
    { startRow: 2, startCol: 1, endRow: 9, endCol: 4 },
  );
  const again = addName(result.store, "orders.csv", "反向", rect(0, 0, 0, 0));
  assert.equal(again.store, result.store, "a rejected name leaves the store untouched");
  assert.equal(again.error, "这个名称已经用过");
});

test("lookup ignores case and the summary names the latest", () => {
  const store = addName({}, "orders.csv", "Total", rect(0, 0, 0, 0)).store;
  assert.equal(findName(namesFor(store, "orders.csv"), "total")?.name, "Total");
  assert.equal(findName(namesFor(store, "orders.csv"), "missing"), null);
  assert.equal(namesSummary([]), "还没有名称");
  assert.match(namesSummary(namesFor(store, "orders.csv")), /1 个名称 · 最近「Total」/);
});

test("an emptied sheet loses its storage key", () => {
  const store = addName({}, "orders.csv", "a", rect(0, 0, 0, 0)).store;
  const cleared = withNames(store, "orders.csv", []);
  assert.deepEqual(Object.keys(cleared), []);
  assert.deepEqual(namesFor(cleared, "orders.csv"), []);
});

test("stored names parse defensively", () => {
  assert.deepEqual(parseNameStore(null), {});
  assert.deepEqual(parseNameStore("not json"), {});
  assert.deepEqual(parseNameStore("[]"), {});
  const stored = JSON.stringify({
    "orders.csv": [
      { name: "ok", startRow: 0, startCol: 0, endRow: 1, endCol: 1, at: "t" },
      { name: "A1", startRow: 0, startCol: 0, endRow: 0, endCol: 0, at: "t" },
      { name: "neg", startRow: -1, startCol: 0, endRow: 0, endCol: 0, at: "t" },
      { name: "dup", startRow: 0, startCol: 0, endRow: 0, endCol: 0, at: "t" },
      { name: "DUP", startRow: 1, startCol: 1, endRow: 1, endCol: 1, at: "t" },
    ],
    "bad.csv": "nope",
  });
  const parsed = parseNameStore(stored);
  assert.deepEqual(Object.keys(parsed), ["orders.csv"]);
  assert.deepEqual(
    parsed["orders.csv"].map((entry) => entry.name),
    ["ok", "dup"],
  );
  assert.equal(NAMES_KEY, "csvx.names.v1");
});

test("a stored list survives write → read unchanged", () => {
  const store = addName({}, "orders.csv", "区间", rect(1, 2, 3, 4)).store;
  const back = parseNameStore(JSON.stringify(store))["orders.csv"];
  assert.deepEqual(back, namesFor(store, "orders.csv"));
  assert.equal(rangeLabel(back[0]), "C2:E4");
});
