// Distinct-value copy: TSV, label and the cap hint.
import test from "node:test";
import assert from "node:assert/strict";
import { FREQUENCY_LIMIT, frequencyCopyText, frequencyHint, frequencyLabel, valuesCopyHint, valuesCopyLabel, valuesCopyText, VALUE_COPY_LIMIT } from "../src/lib/columnvalues.ts";

test("values copy as value<TAB>count lines", () => {
  const text = valuesCopyText([
    ["Tijuana", "651"],
    ["CDMX", "629"],
    ["", ""],
  ]);
  assert.equal(text, "Tijuana\t651\nCDMX\t629");
  assert.equal(valuesCopyText([]), "");
});

test("labels and hints describe the cap", () => {
  assert.equal(valuesCopyLabel(0), "复制本列取值");
  assert.equal(valuesCopyLabel(8), "复制本列取值 (8)");
  assert.equal(valuesCopyHint(8), "8 个不同值");
  assert.equal(valuesCopyHint(VALUE_COPY_LIMIT), "已取前 100 个不同值（按后端分组顺序）");
  assert.equal(VALUE_COPY_LIMIT, 100);
});

test("frequency copy keeps the backend's order and takes only ten", () => {
  const rows = Array.from({ length: 12 }, (_, i) => [`v${i}`, String(100 - i)]);
  const text = frequencyCopyText(rows);
  assert.equal(text.split("\n").length, FREQUENCY_LIMIT);
  assert.equal(text.split("\n")[0], "v0\t100");
  assert.equal(frequencyLabel(12), "复制频次前 10（10）");
  assert.equal(frequencyHint(12), "已取频次最高的 10 个值");
  assert.equal(frequencyCopyText([]), "");
});
