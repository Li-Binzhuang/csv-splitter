// Type distribution: grouping, text and label.
import test from "node:test";
import assert from "node:assert/strict";
import { distributionLabel, distributionText, typeDistribution } from "../src/lib/typedistribution.ts";

const columns = [
  { name: "id", kind: "number" },
  { name: "city", kind: "text" },
  { name: "amount", kind: "integer" },
  { name: "note", kind: "text" },
  { name: "ts", kind: "date" },
];

test("columns group by badge, in first-seen order", () => {
  const groups = typeDistribution(columns);
  assert.deepEqual(groups.map((group) => group.short), ["数", "文", "日"]);
  assert.deepEqual(groups[0].columns, ["id", "amount"]);
  assert.deepEqual(groups[1].columns, ["city", "note"]);
  assert.equal(groups[2].count, 1);
});

test("text and label describe the whole sheet", () => {
  const text = distributionText(typeDistribution(columns));
  assert.equal(text.split("\n")[0], "数 (2): id, amount");
  assert.match(text, /文 \(2\): city, note/);
  assert.match(text, /日 \(1\): ts/);
  assert.equal(distributionLabel(5), "复制类型分布（5 列）");
});
