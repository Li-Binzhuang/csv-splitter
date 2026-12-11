// Lookup report: the number of rows that found no partner, and the filter that shows only those.
import test from "node:test";
import assert from "node:assert/strict";
import { lookupStatusText, missingClause, parseLookupCounts, parseOverwritten } from "../src/lib/lookupreport.ts";

test("the three numbers are read back from the job message", () => {
  const counts = parseLookupCounts(["读取 30 行", "matched 25 of 30; missing 5"]);
  assert.deepEqual(counts, { matched: 25, rows: 30, missing: 5 });
});

test("no summary means no numbers, never a guess", () => {
  assert.equal(parseLookupCounts(undefined), null);
  assert.equal(parseLookupCounts([]), null);
  assert.equal(parseLookupCounts(["已生成 lookup.csv"]), null);
  // A different reading of the same words must not be half-matched into a made-up count.
  assert.equal(parseLookupCounts(["matched some of it"]), null);
});

test("the sentence names how many rows found no partner", () => {
  assert.equal(
    lookupStatusText("out.csv", { matched: 25, rows: 30, missing: 5 }),
    "已生成 out.csv：25 / 30 行匹配上，5 行没有匹配（显示 #N/A）",
  );
  // Zero missing is worth saying out loud too — it is the answer to the same question.
  assert.equal(
    lookupStatusText("out.csv", { matched: 30, rows: 30, missing: 0 }),
    "已生成 out.csv：30 行全部匹配上了",
  );
  // Without numbers the old sentence stands, rather than a number nobody measured.
  assert.equal(lookupStatusText("out.csv", null), "已生成 out.csv（匹配不到的行显示 #N/A）");
});

test("the filter clause lands on the column the output file actually has", () => {
  // Column kept its name.
  assert.equal(missingClause(["city"], ["city", "city_ref"]), "city=#N/A");
  // Column was renamed to `<name>_ref` on collision; the clause follows the written name.
  assert.equal(missingClause(["city"], ["city_ref"]), "city_ref=#N/A");
  // Blank names are skipped, so the first real column is used.
  assert.equal(missingClause(["  ", "city"], ["city", "city_ref"]), "city=#N/A");
  // Nothing usable written → no clause, so the dialog shows the number without a dead button.
  assert.equal(missingClause(["city"], []), null);
  assert.equal(missingClause([], ["city"]), null);
});

// 覆盖同名文件是「写」的后果：不说，用户会以为上次的结果还在。这个接口原来一句都不说。
test("an overwritten output is named in the sentence", () => {
  const overwritten = parseOverwritten(["覆盖了同名文件 orders-lookup.csv", "matched 25 of 30; missing 5"]);
  assert.equal(overwritten, "orders-lookup.csv");
  assert.equal(parseOverwritten(["matched 25 of 30; missing 5"]), null);
  const text = lookupStatusText("orders-lookup.csv", { matched: 25, rows: 30, missing: 5 }, overwritten);
  assert.match(text, /覆盖了上一次的同名结果/, "同名时不要重复文件名");
  assert.match(text, /5 行没有匹配/);
});
