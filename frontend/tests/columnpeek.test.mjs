// Column peek: fill counts, longest value and lines.
import test from "node:test";
import assert from "node:assert/strict";
import { peekSummary, peekSummaryLine, peekTitle, PEEK_LIMIT } from "../src/lib/columnpeek.ts";

test("the summary counts filled and blank cells", () => {
  const summary = peekSummary(["Puebla", "", "CDMX", "  ", "Tijuana"]);
  assert.equal(summary.total, 5);
  assert.equal(summary.filled, 3);
  assert.equal(summary.blank, 2);
  assert.equal(summary.longest, "Tijuana");
});

test("titles and summary lines stay readable", () => {
  assert.equal(peekTitle("city"), "city · 前 100 行");
  assert.equal(peekTitle("city", 5), "city · 前 5 行");
  assert.equal(PEEK_LIMIT, 100);
  assert.equal(peekSummaryLine({ total: 3, filled: 3, blank: 0, longest: "" }), "3 行 · 非空 3 · 空 0");
  const long = "x".repeat(40);
  const line = peekSummaryLine({ total: 2, filled: 1, blank: 1, longest: long });
  assert.match(line, /最长 40 字（x+…）/);
});
