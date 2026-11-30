// Report builder: sections become the comma-line spec the backend parses.
import test from "node:test";
import assert from "node:assert/strict";
import {
  REPORT_SECTIONS,
  buildSpecText,
  selectedSections,
  specBrief,
  toggleSection,
} from "../src/lib/reportspec.ts";

test("sections build the documented spec lines", () => {
  const choices = selectedSections({ summary: "", columns: "city,amount", quality: "" });
  assert.equal(buildSpecText("Orders", choices), "title,Orders\nsummary\ncolumns,city,amount\nquality");
});

test("arguments stay with their section", () => {
  const choices = selectedSections({ rows: "5", groups: "city", chart: "amount" });
  assert.equal(buildSpecText("", choices), "rows,5\ngroups,city\nchart,amount");
  assert.equal(specBrief(choices), "rows · groups · chart");
  assert.equal(specBrief([]), "no sections selected");
});

test("toggling adds and removes a section", () => {
  const summary = REPORT_SECTIONS[0];
  let choices = {};
  choices = toggleSection(choices, summary);
  assert.deepEqual(Object.keys(choices), ["summary"]);
  choices = toggleSection(choices, summary);
  assert.deepEqual(Object.keys(choices), []);
});
