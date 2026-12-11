// 「这张表哪里有问题？」——三句话必须各自指向具体位置，且顺序说明严重性（列数不齐 > 空值 > 重复）。
import test from "node:test";
import assert from "node:assert/strict";
import { healthFindings, hasHealthIssues, raggedSamplingNote } from "../src/lib/health.ts";

const column = (over) => ({
  name: "c",
  rows: 100,
  ragged: 0,
  empty: 0,
  nonEmpty: 100,
  distinct: 100,
  numeric: null,
  top: [],
  ...over,
});

test("a broken sheet gets three findings, each naming a place", () => {
  const columns = [
    column({ name: "id", distinct: 100 }),
    column({ name: "city", empty: 40, top: [["", 40], ["Puebla", 30], ["CDMX", 30]] }),
    column({ name: "note", ragged: 7, top: [["ok", 60], ["dup", 25]] }),
  ];
  const findings = healthFindings(columns);
  assert.equal(findings.length, 3);
  // 列数不齐会污染后面每个数字，排第一；空值影响结论；重复只是提示。
  assert.deepEqual(findings.map((f) => f.kind), ["ragged", "empty", "duplicate"]);
  assert.match(findings[0].line, /7 行和表头的列数不一致/);
  assert.equal(findings[0].column, "note");
  assert.match(findings[1].line, /「city」有 40 个空值（40\.0%）/);
  // 出现次数最多的那个值就是答案（这里是 note 列的 ok，60 次），并给出占比，让「正常分类」和「异常重复」可分辨。
  assert.match(findings[2].line, /「note」里「ok」出现 60 次（占 60\.0%）/);
});

test("an empty cell is not a duplicate", () => {
  const findings = healthFindings([column({ name: "city", empty: 90, top: [["", 90]] })]);
  assert.equal(findings.length, 1);
  assert.equal(findings[0].kind, "empty");
});

test("a tidy sheet says nothing at all", () => {
  assert.equal(hasHealthIssues([column({}), column({ name: "b", top: [["x", 1]] })]), false);
  assert.deepEqual(healthFindings([]), []);
});

test("a long value is shortened but still points at its column", () => {
  const long = "x".repeat(80);
  const findings = healthFindings([column({ name: "raw", top: [[long, 5]] })]);
  assert.equal(findings[0].kind, "duplicate");
  assert.ok(findings[0].line.includes("…"), findings[0].line);
  assert.equal(findings[0].column, "raw");
});

// 采样视图没算过 ragged：不说话会被读成「列数没问题」，所以必须有这句边界说明。
test("a sampled view says that ragged was not checked", () => {
  const note = raggedSamplingNote(false, 50_000);
  assert.equal(note, "列数不齐只查了前 50,000 行样本；全表要点「完整档案」");
  // 点「完整档案」之后这句话就该消失：那时 ragged 是全表真值。
  assert.equal(raggedSamplingNote(true, 50_000), null);
  // 没有行（空表）时不必说：那时也没有「没查到的差异」这个概念。
  assert.equal(raggedSamplingNote(false, 0), null);
});
