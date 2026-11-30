// Outlier bounds: IQR edges, predicate, count and SQL text.
import test from "node:test";
import assert from "node:assert/strict";
import { boundsLabel, countOutliers, iqrBounds, isOutlier, outlierCountSql, quartileSql } from "../src/lib/outliers.ts";

test("IQR bounds and predicates", () => {
  assert.deepEqual(iqrBounds(10, 20), { lower: -5, upper: 35 });
  assert.equal(iqrBounds(20, 10), null);
  assert.equal(isOutlier(-6, { lower: -5, upper: 35 }), true);
  assert.equal(isOutlier(10, { lower: -5, upper: 35 }), false);
  assert.equal(countOutliers([-6, 0, 40, 10], { lower: -5, upper: 35 }), 2);
  assert.match(quartileSql("amount"), /quantile_cont/);
  assert.match(outlierCountSql('we"ird', { lower: 0, upper: 10 }), /COUNT/);
  assert.equal(boundsLabel({ lower: -5, upper: 35 }), "正常范围 -5.0 – 35.0（1.5×IQR）");
});
