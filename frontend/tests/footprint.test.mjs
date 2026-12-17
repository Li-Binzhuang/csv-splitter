// 只分类，不删除：原文件绝不能出现在可删那一栏。
import test from "node:test";
import assert from "node:assert/strict";
import { classify, footprint, footprintHeadline, footprintHiddenNote, footprintListChanged, footprintReadAt, footprintSections, footprintSentence, footprintWhen, footprintWindow, formatBytes } from "../src/lib/footprint.ts";

test("原文件、sidecar、产物各归各位", () => {
  assert.equal(classify("orders.csv").bucket, "original");
  assert.equal(classify("x.csv.idx").bucket, "generated");
  assert.equal(classify("x.csv.journal").bucket, "generated");
  assert.equal(classify("x.csv.journal.redo").bucket, "generated");
  assert.equal(classify("x.csv.parquet").bucket, "generated");
  assert.equal(classify("utf8-20261215-113227/sheet-0.csv").bucket, "generated");
  assert.equal(classify("x.deduped.csv").bucket, "generated");
});

test("journal 的说明说清「删了会丢什么」", () => {
  assert.match(classify("x.csv.journal").note, /丢编辑/);
  assert.match(classify("x.csv.idx").note, /删掉只是/);
});

test("认不出来的临时文件进「不确定」，不进可删", () => {
  assert.equal(classify("weird.tmp").bucket, "unknown");
  assert.match(classify("weird.tmp").note, /先别删/);
});

test("原文件绝不计入可删，字节数只算生成物", () => {
  const summary = footprint([
    { path: "orders.csv", bytes: 1000 },
    { path: "orders.csv.idx", bytes: 40 },
    { path: "utf8-20261215-113227/sheet.csv", bytes: 900 },
  ]);
  assert.equal(summary.original, 1);
  assert.equal(summary.deletable, 2);
  assert.equal(summary.bytesGenerated, 940);
});

test("三种状态的说法", () => {
  assert.match(footprintSentence(footprint([])), /还什么都没留下/);
  assert.match(footprintSentence(footprint([{ path: "mine.csv", bytes: 1 }])), /都是你自己的/);
  assert.match(footprintSentence(footprint([{ path: "x.csv.idx", bytes: 1 }])), /由 csvx 生成/);
});

test("字节格式化", () => {
  assert.equal(formatBytes(999), "999 B");
  assert.equal(formatBytes(2048), "2.0 KB");
  assert.equal(formatBytes(5 * 1024 * 1024), "5.0 MB");
});

// 后端按文件系统顺序返回，同一目录两次能排出两种次序；分类后必须定死（12-15 补）。
test("清单按「类别 → 名字」定死，输入顺序不影响", () => {
  const messy = [
    { path: "zeta.csv", bytes: 1 },
    { path: "utf8-20261215-113227/b.csv", bytes: 1 },
    { path: "alpha.csv", bytes: 1 },
    { path: "x.csv.idx", bytes: 1 },
    { path: "weird.tmp", bytes: 1 },
  ];
  const once = footprint(messy).items.map((item) => item.path);
  const twice = footprint([...messy].reverse()).items.map((item) => item.path);
  assert.deepEqual(once, twice, "两次打开同一目录排出了不同次序");
  assert.deepEqual(once, [
    "utf8-20261215-113227/b.csv",
    "x.csv.idx",
    "weird.tmp",
    "alpha.csv",
    "zeta.csv",
  ]);
  // 三类之间的次序也是定死的：csvx 留下的在前，自己的文件在最后。
  const buckets = footprint(messy).items.map((item) => item.bucket);
  assert.deepEqual(buckets, ["generated", "generated", "unknown", "original", "original"]);
});

// 「删了能省多少」不能把 journal 算进去：删它丢编辑历史（12-15 补）。
test("可删字节不含 journal，只含删了不影响的生成物", () => {
  const summary = footprint([
    { path: "orders.csv", bytes: 1000 },
    { path: "orders.csv.idx", bytes: 40 },
    { path: "orders.csv.journal", bytes: 200 },
    { path: "utf8-20261215-113227/sheet.csv", bytes: 900 },
  ]);
  assert.equal(summary.bytesGenerated, 1140);
  assert.equal(summary.bytesRemovable, 940);
  // 只有 journal 时「可以删」是 0，不是「跟生成物一样多」。
  const onlyJournal = footprint([{ path: "x.csv.journal", bytes: 200 }]);
  assert.equal(onlyJournal.bytesGenerated, 200);
  assert.equal(onlyJournal.bytesRemovable, 0);
  // 两个数字不一致时，句子里要说清差在哪；只有能删的那些时才不必多一句。
  assert.match(footprintSentence(summary), /其中 940 B 删掉不影响数据/);
  assert.match(footprintSentence(footprint([{ path: "x.csv.idx", bytes: 40 }])), /^1 个由 csvx 生成，共 40 B；/);
});

// 大目录不许一次全画、也不许悄悄截断（12-15 补）。
test("超过上限只画前 200 条，并说清还剩多少", () => {
  const many = Array.from({ length: 5000 }, (_, i) => ({ path: `f${String(i).padStart(4, "0")}.csv`, bytes: 1 }));
  const windowed = footprintWindow(footprint(many).items);
  assert.equal(windowed.shown.length, 200);
  assert.equal(windowed.hidden, 4800);
  assert.match(footprintHiddenNote(windowed.hidden), /还有 4800 条没画出来/);
  assert.equal(footprintHiddenNote(0), "");
  const small = footprintWindow(footprint([{ path: "a.csv", bytes: 1 }]).items);
  assert.equal(small.hidden, 0);
});

// 清单里的 .csv 要能点开（和「目录体检」同一手感）；.idx / .journal 不该做成按钮（12-15 补）。
test("清单里只有 .csv 名字可点开", () => {
  assert.ok(dialogSource.includes("onOpenSheet"), "缺 onOpenSheet 回调");
  assert.ok(dialogSource.includes('.csv$/i.test(item.path)'), "没有按 .csv 判断的可点开逻辑");
  assert.ok(dialogSource.includes("link-button"), "可点开的名字没做成 link-button");
});

// 段标题得有样式，否则「csvx 留下的」和普通行长得一样，等于没分段（12-15 补）。
test("段标题在 styles.css 里真的有样式", () => {
  const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
  assert.match(css, /\.footprint-table \.footprint-section td\s*\{/, "缺少 .footprint-section 的样式规则");
});

// 12-15 实测的那个病：规则里写了 `var(--字段名, #f4f4f4)`，可那个变量根本没人定义——
// 于是永远走兜底色，深色主题里是一条刺眼的浅灰带。
//
// 这条测试**扫全部 styles.css**，不是只扫出问题的那一段：只盯一段的话，下一个同类问题还会漏过去。
const DEAD_THEME_VARS = new Set([
  // 下面这些在当前 styles.css 里**被引用但没有定义**（12-15 全份扫描发现 6 个、共 33 处）。
  // 它们都带兜底值，所以界面不至于崩，但颜色不跟主题走——属于「死变量待清理」。
  // 这里显式列出来（而不是让测试放行一切），是为了让**新出现的**未定义变量立刻变红。
  "--accent-soft",
  "--chip",
  "--field",
  "--panel",
  "--surface",
  "--surface-2",
]);

test("styles.css 里引用的主题变量都真的有定义（死变量只允许已知清单）", () => {
  const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
  const defined = new Set([...css.matchAll(/(--[a-z0-9-]+)\s*:/gi)].map((m) => m[1]));
  const used = new Set([...css.matchAll(/var\(\s*(--[a-z0-9-]+)/gi)].map((m) => m[1]));
  const unknown = [...used].filter((name) => !defined.has(name) && !DEAD_THEME_VARS.has(name));
  assert.deepEqual(unknown, [], `styles.css 引用了未定义的主题变量：${unknown.join(", ")}`);
  // 清单本身也要维护：哪个死变量被真正定义了（或不再被引用），就该从清单里删掉。
  const stillDead = [...DEAD_THEME_VARS].filter((name) => used.has(name) && !defined.has(name));
  assert.deepEqual([...DEAD_THEME_VARS].sort(), stillDead.sort(), "死变量清单和现状不符，更新它");
});

// 表内三段分开摆，空的段不许画成空标题（12-15 补）。
test("表内按三类分段，空段不出现", () => {
  const sections = footprintSections(footprint([{ path: "x.csv.idx", bytes: 1 }, { path: "mine.csv", bytes: 1 }]).items);
  assert.deepEqual(sections.map((section) => section.label), ["csvx 留下的", "你自己的文件"]);
  assert.deepEqual(sections.map((section) => section.items.length), [1, 1]);
  const onlyMine = footprintSections(footprint([{ path: "mine.csv", bytes: 1 }]).items);
  assert.deepEqual(onlyMine.map((section) => section.label), ["你自己的文件"]);
});

// 读失败时绝不能说自己看到的是空目录（12-15 修：原来失败会和「空的」同时显示，自相矛盾）。
test("读失败时不替用户确认「目录是空的」", () => {
  const empty = footprint([]);
  assert.match(footprintHeadline(empty), /还什么都没留下/);
  const failed = footprintHeadline(empty, "HTTP 404: dir must be a directory inside root");
  assert.match(failed, /没能读出/);
  assert.ok(!failed.includes("空的") || failed.includes("不算数"), "失败句不许断言目录为空");
  assert.ok(!failed.includes("还什么都没留下"));
});

test("the panel offers a way to look again, and still says it deletes nothing", () => {
  assert.ok(dialogSource.includes("再看一遍"), "缺「再看一遍」按钮");
  assert.ok(dialogSource.includes("footprintHeadline"), "结论句未走 footprintHeadline（失败会被当成空目录）");
});

// 界面文案不许漏出 markdown 星号（12-15 实测漏过一次，与之前那类同一个病）。
// 只查**渲染出来的文案**：注释里的 ** 是写给维护者看的，不会出现在屏幕上。
import { readFileSync } from "node:fs";
const dialogSource = readFileSync(new URL("../src/components/FootprintDialog.tsx", import.meta.url), "utf8")
  .split("\n")
  .filter((line) => !line.trimStart().startsWith("//") && !line.trimStart().startsWith("*"))
  .join("\n");
test("the dialog copy carries no markdown asterisks", () => {
  assert.ok(!dialogSource.includes("**"), "对话框文案里出现了 **（会原样显示给用户）");
});

// 12-15 补：同一个目录在两个面板里，时间不该有两种读法。
test("改于什么时候：远近说法固定，没给时间就不编", () => {
  const now = new Date(2026, 11, 15, 18, 30, 0).getTime();
  const at = (y, m, d, h, min) => new Date(y, m, d, h, min, 0).getTime();
  assert.equal(footprintWhen(now - 20_000, now), "刚刚");
  assert.equal(footprintWhen(now - 7 * 60_000, now), "7 分钟前");
  assert.equal(footprintWhen(now - 125 * 60_000, now), "今天 16:25");
  assert.equal(footprintWhen(at(2026, 11, 14, 9, 5), now), "昨天 09:05");
  assert.equal(footprintWhen(at(2026, 11, 10, 9, 5), now), "12月10日 09:05");
  // 后端没时间（0 / NaN / undefined）→ 空串，界面上不能凭空出现一个时间。
  assert.equal(footprintWhen(undefined, now), "");
  assert.equal(footprintWhen(0, now), "");
  assert.equal(footprintWhen(Number.NaN, now), "");
});

test("表里有「改于」这一列，且整行都跟着变宽", () => {
  assert.ok(dialogSource.includes("<th>改于</th>"), "表头缺「改于」");
  assert.ok(dialogSource.includes("footprintWhen(item.modified, when)"), "行里没按 footprintWhen 显示时间");
  assert.ok(dialogSource.includes("colSpan={4}"), "段标题还按 3 列跨，加上新列会错位");
});

// 12-16：O60——「再看一遍」要把「现在」一起往前挪，否则面板开着十分钟后，
// 重读到的文件仍按刚打开那一刻算，越看越旧。
test("再看一遍会刷新「改于」的时间基准", () => {
  assert.ok(
    dialogSource.includes("const [when, setWhen] = useState(() => Date.now());"),
    "「现在」还是定死的，重读后不会走",
  );
  const moved = dialogSource.indexOf("setWhen(readBack);");
  const applied = dialogSource.indexOf("setState({ items: summary.items, summary })");
  assert.ok(moved >= 0, "重读成功后没把「现在」往前挪");
  assert.ok(applied >= 0 && moved < applied, "「现在」必须在写入新清单之前更新，否则这次重读仍按旧时刻算");
});

// 12-16：点了要有反应——慢目录上「再看一遍」要等一会儿，别让按钮看起来没按动。
test("再看一遍在读的时候会说自己正在读", () => {
  assert.ok(dialogSource.includes("const [busy, setBusy] = useState(false);"), "缺少读取中状态");
  assert.ok(dialogSource.includes("setBusy(true);"), "开始读时没进入读取中");
  assert.ok(dialogSource.includes("} finally {"), "失败路径也必须退出读取中，否则按钮永远卡住");
  assert.ok(dialogSource.includes("disabled={busy}"), "读取中按钮还能再点，会叠请求");
  assert.ok(dialogSource.includes('busy ? "正在读…" : "再看一遍"'), "读取中没有可读的反馈");
});

// 12-16：清单的「读于」和每一行的「改于」不是一回事，界面要把两者分开说。
test("这份清单读于什么时候：只给时刻，没读过就不编", () => {
  const now = new Date(2026, 11, 16, 14, 32, 0).getTime();
  assert.equal(footprintReadAt(new Date(2026, 11, 16, 14, 32, 0).getTime(), now), "这份清单读于 14:32");
  assert.equal(footprintReadAt(new Date(2026, 11, 15, 23, 58, 0).getTime(), now), "这份清单读于 12月15日 23:58（14 小时 34 分前）");
  assert.equal(footprintReadAt(0, now), "");
  assert.equal(footprintReadAt(Number.NaN, now), "");
  assert.equal(footprintReadAt(undefined, now), "");
  // 面板开着不点重读：只看"14:32"看不出这屏已经放了半小时——超过一分钟就把这句话的年龄说出来。
  const readAt = new Date(2026, 11, 16, 14, 32, 0).getTime();
  assert.equal(footprintReadAt(readAt, readAt + 59_000), "这份清单读于 14:32");
  assert.equal(footprintReadAt(readAt, readAt + 3 * 60_000), "这份清单读于 14:32（3 分钟前）");
  assert.equal(footprintReadAt(readAt, readAt + 90 * 60_000), "这份清单读于 14:32（1 小时 30 分前）");
  // 跨天照旧给日期，年龄照样补在括号里（同一套说法，不另起一套）
  assert.equal(
    footprintReadAt(new Date(2026, 11, 15, 23, 58, 0).getTime(), new Date(2026, 11, 16, 9, 0, 0).getTime()),
    "这份清单读于 12月15日 23:58（9 小时 2 分前）",
  );
});

test("面板放着不动时「现在」自己往前走（纯本地计时，不发请求）", () => {
  assert.ok(/setInterval/.test(dialogSource), "没有计时器：面板开着十分钟也一直按打开那一刻算");
  assert.ok(/30_000|30000/.test(dialogSource), "间隔应在半分钟以内，否则年龄会跳着走");
  assert.ok(/clearInterval/.test(dialogSource), "卸载后计时器还在跑，会往已卸载的组件里 setState");
});

test("对话框把读回时刻说在清单上方", () => {
  assert.ok(dialogSource.includes("setReadAt(readBack);"), "读回来没记下时刻");
  assert.ok(dialogSource.includes("footprintReadAt(readAt, when)"), "界面没把这句说出来");
  assert.ok(dialogSource.indexOf("footprintReadAt(readAt, when)") < dialogSource.indexOf("<table"), "这句必须在清单上方，跑到表尾就没人看见");
});

// 12-16：落单 journal 会改错表——界面必须说出来，并给「仍然应用 / 丢弃」两条路。
test("stale journal banner names both choices", () => {
  const table = readFileSync(new URL("../src/components/DataTable.tsx", import.meta.url), "utf8");
  assert.ok(table.includes("stale-journal"), "缺少陈旧编辑提示块");
  assert.ok(table.includes("仍然应用"), "缺少「仍然应用」");
  assert.ok(table.includes("丢弃这条编辑记录"), "缺少「丢弃」");
  assert.ok(/比它还旧/.test(table), "提示必须说明它比表还旧");
});

// 12-17：重读后滚回顶部——但只在目录真变了时才做，同一份清单不打断阅读。
test("重读后要不要回到顶部：只看文件名先后，同名同序就不动", () => {
  assert.equal(footprintListChanged([], []), false, "空清单重读一次也算重排，会无意义地滚回顶部");
  assert.equal(footprintListChanged([], ["a.csv"]), true, "第一次读到东西，位置从无到有");
  assert.equal(
    footprintListChanged(["a.csv", "b.csv.idx"], ["a.csv", "b.csv.idx"]),
    false,
    "同一份目录两次读出来的次序是定死的（类别→名字），不该滚回顶部",
  );
  assert.equal(footprintListChanged(["a.csv", "b.csv.idx"], ["b.csv.idx", "a.csv"]), true, "次序换了，旧位置不再是同一行");
  assert.equal(footprintListChanged(["a.csv"], ["a.csv", "a.csv.idx"]), true, "多了文件，行号整体往后挪");
  assert.equal(footprintListChanged(["a.csv", "b.csv"], ["a.csv"]), true, "少了文件");
});

test("对话框把清单滚回顶部放在成功路径里，且受「重排了」约束", () => {
  assert.ok(dialogSource.includes("const box = useRef<HTMLElement | null>(null);"), "缺滚动容器");
  assert.ok(dialogSource.includes("ref={box}"), "ref 没挂到能滚的 section 上");
  assert.ok(dialogSource.includes("footprintListChanged(lastPaths.current, paths)"), "回落前没判重排");
  const reset = dialogSource.indexOf("box.current.scrollTop = 0");
  const applied = dialogSource.indexOf("setState({ items: summary.items, summary })");
  const catchAt = dialogSource.indexOf("} catch (problem)");
  assert.ok(reset >= 0, "没有滚动回落");
  assert.ok(applied >= 0 && reset > applied, "必须先写入新清单，再滚（否则滚的是旧内容）");
  assert.ok(catchAt >= 0 && reset < catchAt, "失败路径不能滚：读失败时清单还是旧的那份");
  assert.ok(/if \(reordered && box\.current\)/.test(dialogSource), "目录没变时也滚回顶部，会打断阅读");
});
