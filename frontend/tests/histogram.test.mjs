// Histogram: bin edges, SQL shape, count sum and label.
import test from "node:test";
import assert from "node:assert/strict";
import { binEdges, histogramLabel, histogramSql, sumCounts } from "../src/lib/histogram.ts";

test("edges split the range and SQL clamps the last bucket", () => {
  assert.deepEqual(binEdges(0, 10, 2), [{ from: 0, to: 5 }, { from: 5, to: 10 }]);
  assert.equal(binEdges(5, 5, 3)[0].from, 5);
  const sql = histogramSql("amount", 0, 10, 2);
  assert.match(sql, /SELECT CAST\(LEAST\(1, FLOOR/);
  assert.match(sql, /GROUP BY 1 ORDER BY 1/);
  assert.match(histogramSql('we"ird', 1, 2, 5), /"we""ird"/);
  assert.equal(sumCounts([["0", "3"], ["1", "7"], ["2", "bad"]]), 10);
  assert.equal(histogramLabel(0, 10, 5), "5 桶 · 范围 0 – 10");
});
