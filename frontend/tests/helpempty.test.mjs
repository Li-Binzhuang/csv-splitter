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
