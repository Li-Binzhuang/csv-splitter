// Copying sampled top values: TSV text, limit and label.
import test from "node:test";
import assert from "node:assert/strict";
import { copyTopLabel, topCopyText } from "../src/lib/statscopy.ts";

const row = {
  name: "city",
  kind: "text",
  empty: 0,
  distinct: 4,
  sampled: 5000,
  top: [["Puebla", 620], ["CDMX", 600], ["", 5], ["Merida", 30]],
};

test("top values copy as value<TAB>count lines, blanks skipped", () => {
  assert.equal(topCopyText(row), "Puebla\t620\nCDMX\t600\nMerida\t30");
  assert.equal(topCopyText(row, 2), "Puebla\t620\nCDMX\t600");
  assert.equal(topCopyText({ ...row, top: [] }), "");
});

test("the label counts what will be copied", () => {
  assert.equal(copyTopLabel(row), "复制 top 值 (3)");
  assert.equal(copyTopLabel({ ...row, top: [] }), "复制 top 值");
});
