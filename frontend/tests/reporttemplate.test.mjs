// Report templates: parse/save/remove/list by sheet and summary.
import test from "node:test";
import assert from "node:assert/strict";
import {
  parseTemplates,
  removeTemplate,
  REPORT_TEMPLATES_V1,
  saveTemplate,
  templateSummary,
  templatesFor,
} from "../src/lib/reporttemplate.ts";

const tpl = {
  name: "周报",
  path: "orders.csv",
  title: "周报",
  format: "md",
  choices: { summary: "", columns: "city,amount" },
};

test("templates round-trip and stay per sheet", () => {
  const map = saveTemplate(parseTemplates(null), tpl);
  const back = parseTemplates(JSON.stringify(map));
  assert.deepEqual(templatesFor(back, "orders.csv").map((t) => t.name), ["周报"]);
  assert.equal(templatesFor(back, "big.csv").length, 0);
  assert.equal(back["周报"].format, "md");
  assert.deepEqual(back["周报"].choices, { summary: "", columns: "city,amount" });
  assert.equal(removeTemplate(back, "周报")["周报"], undefined);
  assert.equal(parseTemplates("junk")["x"], undefined);
  assert.equal(REPORT_TEMPLATES_V1, "csvx.reporttemplates.v1");
});

test("summary counts sections and format", () => {
  assert.equal(templateSummary(tpl), "2 个区块 · MD");
});
