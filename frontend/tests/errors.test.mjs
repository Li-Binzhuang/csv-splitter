// Error wording: the backend message wins, the status adds the next step.
import test from "node:test";
import assert from "node:assert/strict";
import { describeError, formatError } from "../src/lib/errors.ts";

// Same shape ApiError carries; the helper recognises it structurally.
const ApiError = class extends Error {
  constructor(message, status, endpoint) {
    super(message);
    this.status = status;
    this.endpoint = endpoint;
  }
};

test("status codes map to actionable hints", () => {
  assert.deepEqual(describeError(new ApiError("cell changed", 409, "/edit")), {
    message: "cell changed",
    hint: "服务端没有说清冲突在哪里；先刷新看最新值，再改一次",
  });
  assert.match(describeError(new ApiError("bad field", 400, "/rows")).hint, /检查请求里的字段/);
  assert.match(describeError(new ApiError("no such file", 404, "/meta")).hint, /移动或改名/);
  assert.match(describeError(new ApiError("timeout", 504, "/rows")).hint, /缩小范围/);
  assert.match(describeError(new ApiError("boom", 500, "/rows")).hint, /重试/);
});

test("a refused connection reads as serve not reachable", () => {
  const failure = describeError(new TypeError("Failed to fetch"));
  assert.match(failure.message, /连不上本地服务/);
  // The hint points at the copyable command on the same screen, instead of a sentence to retype from another window.
  assert.match(failure.hint, /复制/);
});

test("unknown errors keep their words and add no hint", () => {
  assert.deepEqual(describeError("weird"), { message: "weird", hint: "" });
});

test("formatError joins message and hint only when there is one", () => {
  assert.equal(formatError(new ApiError("cell changed", 409, "/edit")),
    "cell changed — 服务端没有说清冲突在哪里；先刷新看最新值，再改一次");
  assert.equal(formatError("weird"), "weird");
});

test("a file with no header row is explained, not blamed on the data", async () => {
  const { describeError, stripPath } = await import("../src/lib/errors.ts");
  // ApiError is not exported from errors.ts; the shape is what matters.
  const failure = describeError({
    message: "/private/tmp/edge/empty.csv has no header row",
    status: 422,
    endpoint: "/sheet",
  });
  assert.match(failure.message, /没有表头行/);
  assert.ok(!/header row/.test(failure.message), failure.message);
  assert.match(failure.hint, /导入追加/);
  // The absolute path is noise in a message a person reads.
  assert.equal(stripPath("/private/tmp/edge/empty.csv has no header row"), "empty.csv has no header row");
  assert.equal(stripPath("nothing changed"), "nothing changed");
});

// The browser's own failures are English jargon and they are the most common errors a
// user meets; each one gets a sentence that says what to do, and no English parenthetical.
test("the browser's jargon is translated, not forwarded", async () => {
  const { describeError, formatError } = await import("../src/lib/errors.ts");
  assert.equal(describeError(new TypeError("Failed to fetch")).message, "连不上本地服务");
  assert.equal(describeError(new TypeError("Load failed")).message, "连不上本地服务");
  assert.equal(describeError(new DOMException("The operation was aborted", "AbortError")).message, "已取消");
  assert.match(describeError(new SyntaxError("Unexpected token < in JSON at position 0")).message, /看不懂/);
  // A wrapped error keeps its words; the "Error:" prefix does not.
  assert.equal(formatError(new Error("Cannot read properties of undefined")), "Cannot read properties of undefined");
  assert.equal(formatError(new TypeError("boom")), "boom");
});

// A few backend sentences reach the notice often enough to deserve a readable line. The API
// text stays as it is (it is the contract); the translation lives here.
test("familiar backend failures read in Chinese, without changing the API", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const missing = describeError({ message: "no such file inside the served directory", status: 404 });
  assert.match(missing.message, /不在服务目录/);
  assert.match(missing.hint, /刷新文件列表/);
  const outside = describeError({ message: "out must stay inside root", status: 400 });
  assert.match(outside.message, /保存位置必须在/);
  const binary = describeError({ message: "crates/x.csv is not valid UTF-8", status: 422 });
  assert.match(binary.message, /不是 UTF-8/);
  // Anything unfamiliar keeps the backend's own words rather than a vague stand-in.
  const other = describeError({ message: "unknown parameter keys", status: 400 });
  assert.equal(other.message, "unknown parameter keys");
});

// A chart that refuses because a column has too many categories says so in Chinese, and does
// not name a CLI flag the reader of this screen has never seen.
test("a chart with too many categories explains itself without --flags", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const failure = describeError({
    message: "more than 5000 categories in 'city'; raise --max-points or chart a lower-cardinality column",
    status: 422,
  });
  assert.match(failure.message, /不同取值太多/);
  assert.match(failure.hint, /取值更少的列/);
  assert.ok(!failure.hint.includes("--"), failure.hint);
});

// The refusals core writes for the CLI reach the app through jobs and panels. Each one has to
// read like the limit it is, not like a flag list.
test("the batch refusals read the same way once they reach the app", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const cases = [
    "more than 100 distinct rows; raise --max-keys or dedupe by column",
    "the reference has more than 100000 keys; raise --max-keys, or look up against a smaller table",
    "other.csv has a different header (a,b); pass --ignore-header to append anyway",
    "more than 1000 groups; raise --max-groups or group by a lower-cardinality column",
    "more than 100 distinct values in 'city'; raise --max-columns or pivot on a lower-cardinality column",
    "more than 10000 row keys; raise --max-cells or pivot on fewer columns",
  ];
  for (const message of cases) {
    const failure = describeError({ message, status: 422 });
    assert.notEqual(failure.message, message, `not translated: ${message}`);
    assert.ok(!failure.hint.includes("--"), `hint still names a flag: ${failure.hint}`);
    assert.match(failure.message + failure.hint, /[\u4e00-\u9fff]/, "and it is Chinese");
  }
});

// An empty worksheet is not a failed filter: it needs its own sentence, not the generic 422 hint.
test("an empty worksheet says so in its own words", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const empty = describeError({ message: "xlsx worksheet has no rows", status: 422 });
  assert.match(empty.message, /工作表是空的/);
  assert.match(empty.hint, /工作表标签/);
});

// A journal that cannot be written says the edit did not save, not `os error 13`.
test("a refused write says the edit was not saved", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const denied = describeError({ message: "Permission denied (os error 13)", status: 500 });
  assert.match(denied.message, /没有写入权限/);
  assert.match(denied.message, /没有保存/);
  const full = describeError({ message: "No space left on device (os error 28)", status: 500 });
  assert.match(full.message, /磁盘空间不足/);
});

// Both surfaces can say this: the server's 409 and the CLI's stderr. Saying it in Chinese does
// not depend on which one answered. The server's *live* body is already Chinese, and its own
// hint never reaches the notice (ApiError keeps only `error`), so this row is what supplies
// 「先改一处，再来撤销」 instead of the generic 409 advice 「刷新一下再看最新值」.
test("nothing to undo / redo reads as a state, not an English phrase", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const undo = describeError({ message: "nothing to undo", status: 409 });
  assert.match(undo.message, /还没有可撤销的改动/);
  assert.match(undo.hint, /先改一处/);
  const redo = describeError({ message: "nothing to redo", status: 409 });
  assert.match(redo.message, /还没有被撤销的改动/);
});

// The words `csvx serve` actually answers with today (see crates/cli/src/serve.rs, action=undo).
// Before this, the live 409 fell through to the status-409 fallback and told the reader to
// refresh — a button with an empty stack has nothing to refresh.
test("the live Chinese empty-stack 409 keeps its next step", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const undo = describeError({ message: "还没有可撤销的改动", status: 409 });
  assert.match(undo.hint, /先改一处，再来撤销/);
  assert.doesNotMatch(undo.hint, /刷新/);
  const redo = describeError({ message: "还没有被撤销的改动", status: 409 });
  assert.match(redo.hint, /先撤销一步/);
  assert.doesNotMatch(redo.hint, /刷新/);
});

// Every refusal body pairs its sentence with a next step, and some are far better than a guess
// keyed on the status: the journal-conflict 409 spells out three steps because discarding edits
// cannot be undone. `describeError` used to ignore that field entirely.
test("a refusal keeps the server's own next step, not a guess from the status", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const steps = "① 先看下面的「编辑记录」，确认这些改动是不是你做的；② 要是不想留就丢弃";
  const shown = describeError({
    message: "这条编辑记录引用了这张表里已经没有的内容，所以这次没有写入",
    status: 409,
    hint: steps,
  });
  assert.equal(shown.hint, steps);
  assert.doesNotMatch(shown.hint, /刷新/);
  // No hint from the server: the status fallback is all there is, and it stays.
  const bare = describeError({ message: "some other 409", status: 409 });
  assert.match(bare.hint, /刷新/);
});

// The chart export throws our own English sentinel; the reader should not see it.
test("a canvas-less browser is described, not named", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const shown = describeError(new Error("canvas unavailable"));
  assert.match(shown.message, /绘图表面/);
  assert.match(shown.hint, /浏览器/);
  assert.doesNotMatch(shown.message, /canvas/i);
});

// A write refused because someone else changed the cell first: 409, English body, and it used to be shown
// verbatim in a Chinese notice.
test("a stale write is described, not quoted", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  const shown = describeError(new Error("the value changed; nothing was written"));
  assert.match(shown.message, /在别处被改过了/);
  assert.match(shown.hint, /刷新一下/);
  assert.doesNotMatch(shown.message, /value changed/i);
});

// The backend wraps its own failures in English ("cannot filter: …"); the reader is told which step failed
// and keeps the detail, instead of seeing the wrapper verbatim.
test("a wrapped backend failure names the step, not the English", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  // An unknown cause falls back to the wrapper; a known one wins, because the specific sentence is more use
  // than 「这一步没做成」. That precedence is the point of keeping the catch-alls in their own list.
  const unknown = describeError(new Error("cannot filter: we lost the plot"));
  assert.equal(unknown.message, "这一步没做成");
  const known = describeError(new Error("cannot filter: no such file inside the served directory"));
  assert.match(known.message, /不在服务目录/);
  const column = describeError(new Error("column 'prices' is not in this sheet; available: city, amount"));
  assert.match(column.message, /表里没有这一列/);
  const order = describeError(new Error("cannot order by 'nope': available columns: city, amount"));
  assert.match(order.message, /排序用的列不在表里/);
});

// Three refusals the interface really can produce: a picked column that vanished, a 429 from two overlapping
// jobs, and a directory deleted between listing and opening.
test("refusals the interface can reach are in Chinese too", async () => {
  const { describeError } = await import("../src/lib/errors.ts");
  assert.match(describeError(new Error("cannot export unknown column 'prices': available columns: city")).message, /导出的列在表里找不到了/);
  assert.match(describeError(new Error("too many requests in flight; retry after a moment")).message, /请求太多/);
  assert.match(describeError(new Error("no such directory inside the served root")).message, /目录不在了/);
});

// A specific rule must never be swallowed by a broader one because of where it sits in the file. The catch-alls
// live in their own list and are consulted last, so file order stops mattering.
test("narrow rules win over the catch-alls, wherever they sit", async () => {
  const { readFileSync } = await import("node:fs");
  const source = readFileSync(new URL("../src/lib/errors.ts", import.meta.url), "utf8");
  const generic = source.slice(source.indexOf("const GENERIC_MESSAGES"), source.indexOf("const KNOWN_MESSAGES"));
  assert.ok(generic.includes("^cannot [a-z]"), "the wrapper rule belongs in GENERIC_MESSAGES");
  const known = source.slice(source.indexOf("const KNOWN_MESSAGES"), source.indexOf("function apiFailure"));
  assert.ok(!/\^cannot \[a-z\]\[a-z \]\{2,40\}/.test(known), "the wrapper must not sit in KNOWN_MESSAGES too");
  assert.ok(
    source.indexOf("KNOWN_MESSAGES.find") < source.indexOf("GENERIC_MESSAGES.find"),
    "lookup must try KNOWN_MESSAGES first",
  );
});

// The help panel answers 「这个错是什么意思」 from the same rules the notices use, so the two cannot disagree.
test("the help list is built from the rules, not written twice", async () => {
  const { refusalHelp } = await import("../src/lib/errors.ts");
  const rows = refusalHelp();
  assert.ok(rows.length >= 15, `expected the translated refusals, got ${rows.length}`);
  assert.ok(rows.every((row) => row.message && row.hint), "each row needs what it means and what to do");
  const ids = new Set(rows.map((row) => row.id));
  assert.equal(ids.size, rows.length, "ids must be unique, they are the table keys");
  assert.ok(rows.some((row) => /撤销/.test(row.message)));
});

// 「这是什么意思」 belongs on failures only: the help panel explains refusals by their sentence, so offering it on
// 「已写入 1 格」 would send people to a page with nothing for them.
test("only a failure offers the help lookup", async () => {
  const { isErrorNotice } = await import("../src/lib/notice.ts");
  for (const failure of [
    "已写入 0 格；没有写入权限",
    "这个文件不在服务目录里了",
    "导出的列在表里找不到了",
    "同时进行的请求太多了",
    "这个单元格在你打开后已被改过——没有写入，已重新加载",
  ]) {
    assert.equal(isErrorNotice(failure), true, failure);
  }
  for (const success of ["已写入 1 格", "缓存已预热——排序与筛选的深页会直接定位索引", "已打包 1 卷，正在下载 z-1卷.zip"]) {
    assert.equal(isErrorNotice(success), false, success);
  }
});

// The help entry sends a whole notice sentence as the query («… — 可能被移动、改名或删掉：刷新文件列表再选一次»), while
// the rows are short. Plain includes matched nothing, so asking for help right after an error led to an empty page.
test("a whole notice sentence still finds its explanation", async () => {
  const { filterRefusalHelp, refusalHelp } = await import("../src/lib/errors.ts");
  const rows = refusalHelp();
  const notice = "这个文件不在服务目录里了 — 可能被移动、改名或删掉：刷新文件列表再选一次";
  const hits = filterRefusalHelp(rows, notice);
  assert.ok(hits.length >= 1, "整句查询必须能定位到条目");
  assert.match(hits[0].message, /文件不在服务目录/);

  // A short query keeps working, and an empty query lists everything.
  assert.ok(filterRefusalHelp(rows, "撤销").some((row) => /撤销/.test(row.message)));
  assert.equal(filterRefusalHelp(rows, "").length, rows.length);
  // A reworded sentence still lands on the closest row rather than on nothing.
  const reworded = filterRefusalHelp(rows, "文件不在服务目录里了，请重新选一次");
  assert.ok(reworded.length >= 1);
});

// 422 的通用 hint 是「条件不满足」，但权限被拒不是条件问题：要用能照着做的那一句，
// 否则界面读起来像「数据有问题」，而不是「这个文件打不开」。
test("a permission failure gets the permission hint, not the generic 422 one", () => {
  const denied = describeError(new ApiError("没有权限读取这个文件（错误码 13）", 422, "/sheet"));
  assert.equal(denied.message, "没有权限读取这个文件（错误码 13）");
  assert.match(denied.hint, /权限/);
  assert.doesNotMatch(denied.hint, /现有数据无法满足/);
  const other = describeError(new ApiError("这一列不能求和", 422, "/stats"));
  assert.equal(other.hint, "现有数据无法满足这个条件");
});

// 撤销/重做带着「看到的是哪一版」的戳；别处又改过之后，服务端回的是两句话：
// 「the journal changed since that stamp」和「another writer holds the journal」（带英文 hint）。
// 它们以前原样进提示条 —— 界面上不该出现端点名和 "retry in a moment"。
test("the two journal 409s say what happened instead of naming /journal", () => {
  const changed = describeError(new ApiError("the journal changed since that stamp", 409, "/edit"));
  assert.equal(changed.message, "这个文件在别的地方又被改过了");
  assert.match(changed.hint, /再点一次撤销或重做/);

  const locked = describeError(new ApiError("another writer holds the journal", 409, "/edit"));
  assert.equal(locked.message, "另一个窗口正在写这个文件");
  assert.match(locked.hint, /再点一次/);

  // core 里的措辞带路径（journal.rs）：同一句话、多了文件名，也要认。
  const core = describeError(new ApiError("another writer holds /tmp/x/journal.jsonl; retry in a moment", 409, "/edit"));
  assert.equal(core.message, "另一个窗口正在写这个文件");

  for (const failure of [changed, locked, core]) {
    assert.doesNotMatch(failure.message + failure.hint, /journal|retry|re-read/i);
  }
});
