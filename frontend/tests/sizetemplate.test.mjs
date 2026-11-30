// Size templates: parse/save/list/remove and summary.
import test from "node:test";
import assert from "node:assert/strict";
import {
  parseSizeTemplates,
  removeSizeTemplate,
  saveSizeTemplate,
  SIZE_TEMPLATES_V1,
  sizeSummary,
  sizeTemplatesFor,
} from "../src/lib/sizetemplate.ts";

const tpl = { name: "紧凑", path: "orders.csv", widths: { id: 60, city: 120 }, height: 20 };

test("size templates round-trip and stay per sheet", () => {
  const map = saveSizeTemplate(parseSizeTemplates(null), tpl);
  const back = parseSizeTemplates(JSON.stringify(map));
  assert.deepEqual(back["紧凑"].widths, { id: 60, city: 120 });
  assert.equal(back["紧凑"].height, 20);
  assert.deepEqual(sizeTemplatesFor(back, "orders.csv").map((t) => t.name), ["紧凑"]);
  assert.equal(sizeTemplatesFor(back, "big.csv").length, 0);
  assert.equal(removeSizeTemplate(back, "紧凑")["紧凑"], undefined);
  assert.equal(SIZE_TEMPLATES_V1, "csvx.sizetemplates.v1");
  assert.equal(sizeSummary(tpl), "2 列宽 · 行高 20px");
  assert.equal(sizeSummary({ ...tpl, height: null }), "2 列宽 · 行高 自动");
});
