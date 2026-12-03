// 报表面板 offers buttons, not a syntax to memorise.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { REPORT_KINDS, reportSpec } from "../src/lib/reportkinds.ts";

test("the four argument-free sections are the ones the backend accepts", () => {
  // Checked with curl: summary/columns/rows/quality → 200; groups/chart/compare/datecounts → 422.
  assert.deepEqual(REPORT_KINDS.map((kind) => kind.id), ["summary", "columns", "quality", "rows"]);
});

test("every button is in Chinese and says what it gives you", () => {
  for (const kind of REPORT_KINDS) {
    assert.ok(kind.label.length >= 2, kind.id);
    assert.ok(!/[a-z]/.test(kind.label), `${kind.label} 还带英文`);
    assert.ok(kind.hint.length > 6, `${kind.id} 需要一句说明`);
  }
});

test("the spec handed to the backend is the section name, nothing else", () => {
  assert.equal(reportSpec(REPORT_KINDS[0]), "summary");
});

test("the panel renders those buttons from this list, not a second copy", () => {
  const body = readFileSync(new URL("../src/components/ReportPanel.tsx", import.meta.url), "utf8");
  assert.ok(body.includes("REPORT_KINDS"), "面板必须遍历 REPORT_KINDS");
  assert.ok(!body.includes("例如：summary"), "占位文案里的表达式示例应移进高级区");
});
