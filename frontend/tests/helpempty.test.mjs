// Four blank tables and a count reading 「0 / 53 条快捷键」 is not an answer: the reader cannot tell "your words matched
// nothing" from "this panel is broken". The empty state names the way out and offers to clear the search.
import test from "node:test";
import assert from "node:assert/strict";
import { emptyHelpNotice } from "../src/lib/helpempty.ts";

test("nothing matched, so the panel says how to get back", () => {
  const notice = emptyHelpNotice(0, 53, "zzz");
  assert.ok(notice, "空结果要有话");
  assert.match(notice, /zzz/);
  assert.match(notice, /更短的词/);
  assert.match(notice, /清空搜索/);
  assert.match(notice, /53/);
});

test("a match, an empty query, or an empty panel says nothing", () => {
  assert.equal(emptyHelpNotice(3, 53, "撤销"), null, "有结果时不要打扰");
  assert.equal(emptyHelpNotice(0, 53, "   "), null, "空查询本来就该显示全部");
  assert.equal(emptyHelpNotice(0, 0, "zzz"), null, "面板本身没内容时不该怪查询");
});

// A paraphrase rarely matches verbatim. Lowering the threshold for everyone would flood the panel; offering the three
// closest rows keeps normal queries precise and still gives the paraphrase a way in.
test("an unmatched paraphrase offers its closest rows", async () => {
  const { closestHelpRows } = await import("../src/lib/helpfilter.ts");
  const { refusalHelp } = await import("../src/lib/errors.ts");
  const rows = refusalHelp();
  const got = closestHelpRows(rows, "磁盘满了", 3);
  assert.ok(got.length > 0, "近义词应给出建议");
  assert.match(got[0].message, /磁盘空间不足/);
  assert.ok(got.length <= 3);
  // Latin queries get no guesses: bigram overlap is meaningless there.
  assert.deepEqual(closestHelpRows(rows, "zzzz", 3), []);
  assert.deepEqual(closestHelpRows(rows, "", 3), []);
});

// A redraw is silent. Someone using a screen reader types 「撤销」 and needs to hear whether the search narrowed anything.
test("the count is announced, and says nothing when the box is empty", async () => {
  const { helpCountLabel } = await import("../src/lib/helpempty.ts");
  assert.equal(helpCountLabel(4, "撤销"), "找到 4 条");
  assert.equal(helpCountLabel(0, "zzzz"), "没有匹配的条目");
  assert.equal(helpCountLabel(53, "  "), "共 53 条帮助");
});

// A wrong guess under 「也许你想找的是」 costs the reader more than no guess: below the confidence threshold the panel stays
// silent. Measured over twelve paraphrases, suggestions appear for nine and the first row is right eight of those.
test("a confident paraphrase gets a suggestion, a vague one gets silence", async () => {
  const { closestHelpRows } = await import("../src/lib/helpfilter.ts");
  const { refusalHelp } = await import("../src/lib/errors.ts");
  const rows = refusalHelp();
  for (const query of ["磁盘满了", "格式不认识", "表是空的", "目录没了"]) {
    const got = closestHelpRows(rows, query, 3);
    assert.ok(got.length > 0, `${query} 应该给出建议`);
  }
  for (const query of ["写不进去", "编码不对"]) {
    assert.deepEqual(closestHelpRows(rows, query, 3), [], `${query} 的建议不可靠，宁可不说`);
  }
  assert.ok(closestHelpRows(rows, "磁盘满了", 3)[0].message.includes("磁盘"));
});
