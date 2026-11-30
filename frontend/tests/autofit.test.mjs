// Autofit: display width, clamping and one width per column.
import test from "node:test";
import assert from "node:assert/strict";
import { AUTOFIT_MAX, AUTOFIT_MIN, autofitSummary, autofitWidth, autofitWidths, displayWidth } from "../src/lib/autofit.ts";

test("autofit returns one width per visible column", () => {
  assert.equal(displayWidth("abc"), 3);
  assert.equal(displayWidth("金额"), 4);
  assert.equal(autofitWidth("id", ["1", "22"]), AUTOFIT_MIN);
  assert.equal(autofitWidth("x", ["y".repeat(100)]), AUTOFIT_MAX);
  const widths = autofitWidths(["id", "city"], [["1", "Puebla"], ["2", "Monterrey"]]);
  assert.equal(Object.keys(widths).length, 2);
  assert.equal(widths.id, AUTOFIT_MIN);
  assert.equal(widths.city > widths.id, true);
  assert.equal(autofitSummary(2), "已自适应 2 列");
});
