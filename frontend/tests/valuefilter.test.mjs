// Value multi-select filtering: ticking N values produces one `in` clause with N
// values, the clause reads back in words, and dodgy values are reported instead
// of silently dropped.
import test from "node:test";
import assert from "node:assert/strict";
import {
  VALUE_LIMIT,
  VALUE_OPTIONS,
  buildValueFilter,
  selectAllValues,
  toggleValue,
  unskippableValues,
  sampledValueSource,
  valueOptions,
  valuePickLabel,
  valueSourceLabel,
  valuePreview,
} from "../src/lib/valuefilter.ts";
import { describeClause, describeValueList, parseClause } from "../src/lib/filterchips.ts";

const rows = [
  ["Puebla", "625000"],
  ["CDMX", "625000"],
  ["Cancun", "625000"],
  ["", "12"],
  ["", "3"],
];

// Acceptance for area EW: ticking N values yields N values inside the clause.
test("ticking values produces one list clause with exactly those values", () => {
  let picked = [];
  for (const value of ["Puebla", "CDMX", "Cancun"]) picked = toggleValue(picked, value);
  const built = buildValueFilter("city", picked);
  assert.deepEqual(built.clauses, ["city in Puebla,CDMX,Cancun"]);
  assert.deepEqual(built.skipped, []);
  assert.equal(parseClause(built.clauses[0]).values.length, picked.length, "clause values = ticked values");
});

test("the empty value becomes its own empty clause", () => {
  const built = buildValueFilter("city", ["", "Puebla"]);
  assert.deepEqual(built.clauses, ["city empty", "city in Puebla"]);
});

test("no selection and no column produce no clause", () => {
  assert.deepEqual(buildValueFilter("city", []).clauses, []);
  assert.deepEqual(buildValueFilter("", ["Puebla"]).clauses, []);
});

test("values that cannot travel in a comma list are reported, not dropped silently", () => {
  const built = buildValueFilter("note", ["ok", "a,b", "x|y"]);
  assert.deepEqual(built.clauses, ["note in ok"]);
  assert.deepEqual(built.skipped, ["a,b", "x|y"]);
  assert.deepEqual(unskippableValues(["ok", "a,b"]), ["a,b"]);
});

test("the list clause is capped but keeps the first values", () => {
  const many = Array.from({ length: VALUE_LIMIT + 5 }, (_, index) => `v${index}`);
  const built = buildValueFilter("city", many);
  assert.equal(parseClause(built.clauses[0]).values.length, VALUE_LIMIT);
  assert.equal(built.clauses[0].includes("v4,"), true, "first values survive the cap");
});

test("toggling adds and removes the same value", () => {
  assert.deepEqual(toggleValue([], "a"), ["a"]);
  assert.deepEqual(toggleValue(["a", "b"], "a"), ["b"]);
  assert.deepEqual(toggleValue(["a"], "b"), ["a", "b"]);
});

test("options come from groupby rows and skip empty values", () => {
  const options = valueOptions(rows);
  assert.equal(options.length, 3);
  assert.deepEqual(options[0], { value: "Puebla", count: 625000 });
  assert.equal(options.some((option) => option.value === ""), false);
  assert.equal(VALUE_OPTIONS >= 10, true);
  assert.deepEqual(selectAllValues(options), ["Puebla", "CDMX", "Cancun"]);
});

test("clauses read in words everywhere the user looks", () => {
  assert.equal(describeValueList("city", ["Puebla", "CDMX"]), "city 属于 Puebla、CDMX");
  assert.equal(describeValueList("city", ["Puebla", "CDMX", "Cancun"]), "city 属于 Puebla、CDMX 等 3 个值");
  assert.equal(describeValueList("city", []), "city 取值为空");
  assert.equal(describeClause("city in Puebla,CDMX"), "city 属于 Puebla、CDMX");
  assert.equal(valuePreview("city", ["Puebla"]), "city 属于 Puebla");
  assert.equal(valuePreview("city", []), "还没有选值");
  assert.equal(valuePickLabel([]), "按选中值筛选");
  assert.equal(valuePickLabel(["a", "b"]), "按选中值筛选（2）");
});

test("parsing an in-clause tolerates spacing and rejects an empty list", () => {
  assert.deepEqual(parseClause("city in Puebla, CDMX"), {
    column: "city",
    op: "in",
    value: "Puebla, CDMX",
    values: ["Puebla", "CDMX"],
  });
  assert.equal(parseClause("city in "), null);
  assert.equal(parseClause("city in ,,"), null);
  assert.equal(parseClause("amount>=1000").op, ">=", "ordinary clauses still parse");
});

test("high-cardinality columns fall back to sampled values, labelled as a sample", () => {
  const columns = [
    { name: "id", top: [["0", 2], ["7", 2]] , sampled: 5000 },
    { name: "city", top: [["Puebla", 500]], sampled: 5000 },
  ];
  const source = sampledValueSource(columns, "id");
  assert.equal(source.sampled, true);
  assert.equal(source.sampledRows, 5000);
  assert.deepEqual(source.options.map((option) => option.value), ["0", "7"]);
  assert.match(valueSourceLabel(source), /样本/);
  assert.deepEqual(sampledValueSource(columns, "missing").options, []);
  assert.equal(valueSourceLabel({ options: [], sampled: false }), "这一列没有可选值，直接用上面的条件");
  assert.equal(valueSourceLabel({ options: [{ value: "a", count: 1 }], sampled: false }), "前 1 个取值");
});
