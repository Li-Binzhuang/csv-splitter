// 「这张表哪里有问题？」——三句话必须各自指向具体位置，且顺序说明严重性（列数不齐 > 空值 > 重复）。
import test from "node:test";
import assert from "node:assert/strict";
import { healthFindings, hasHealthIssues, locateClause, locateTitle, raggedSamplingNote } from "../src/lib/health.ts";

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

// /analyze 与 /stats 两个接口的列形状不同：前者有 rows/ragged/distinct，后者有 sampled/unique。体检要把两者都认出来，
// 否则「列数不齐」这一行在只拿到采样档案的界面上会永远消失（实测就是这样丢过一次）。
test("both profile shapes feed the same findings", async () => {
  const { readFileSync } = await import("node:fs");
  const panel = readFileSync(new URL("../src/components/StatsPanel.tsx", import.meta.url), "utf8");
  assert.match(panel, /anyColumn\.rows \?\? anyColumn\.sampled/, "rows 与 sampled 都要认");
  assert.match(panel, /anyColumn\.distinct \?\? anyColumn\.unique/, "distinct 与 unique 都要认");
  assert.match(panel, /anyColumn\.ragged \?\? 0/, "离开 /analyze 就没有 ragged，必须回落到 0 而不是 undefined");
});

// 「点进去」必须真的会缩小表格，而不是只把列名填进搜索框：
//   空值 → 只看这一列为空的行；重复值 → 只看这一列等于那个值的行；列数不齐 → 老实说做不到。
test("clicking a finding narrows the grid, or says it cannot", () => {
  const columns = [
    // Puebla 只出现 5 次：让「重复最多的值」确实是 note 列的 dup（30 次），而不是把正常分类当成重复。
    column({ name: "city", empty: 40, top: [["", 40], ["Puebla", 5]] }),
    column({ name: "note", top: [["dup", 30]] }),
  ];
  const [empty, duplicate] = healthFindings(columns);
  // 子句格式与菜单一致（`city empty` / `note=dup`），不是自定义语法。
  assert.equal(locateClause(empty), "city empty");
  assert.equal(locateClause(duplicate), "note=dup");
  const ragged = { kind: "ragged", line: "x", column: "note", row: null, weight: 3 };
  assert.equal(locateClause(ragged), null, "列数不齐目前筛不出来，不许假装能");
  assert.match(locateTitle(ragged), /筛不出来/);
});

// 工具栏按钮叫「体检」，命令面板里也必须搜得到同一个词——否则用户从按钮记住的名词，
// 换成键盘找的时候就消失了（实测：搜「体检」曾返回空，搜「统计」才有结果）。
test("the palette finds the health panel by the name on the button", async () => {
  const { MENUS } = await import("../src/lib/menus.ts");
  const { filterCommands } = await import("../src/lib/commandpalette.ts");
  const commands = MENUS.flatMap((menu) =>
    menu.items.map((item) => ({
      id: item.id,
      label: item.label,
      menu: menu.label,
      section: item.section ?? "",
      keywords: item.keywords ?? [],
    })),
  );
  for (const query of ["体检", "健康", "空值", "重复"]) {
    const found = filterCommands(commands, query).map((row) => row.id);
    assert.ok(found.includes("panel:stats"), `搜「${query}」找不到体检：${found.join(",")}`);
  }
});

// 真实脏数据里最伤人的一类：看着是数字、其实是文本。它不报错，只让合计算不出来（或只加干净的行，得一个看起来合理的小数字）。
test("numbers that are text become a finding that can be located", () => {
  const findings = healthFindings(
    [column({ name: "amount" })],
    [{ column: "amount", count: 15, value: "¥1,234.00", sampled: 30 }],
  );
  const found = findings.find((f) => f.kind === "text-number");
  assert.ok(found, "没有给出「像数字的文本」这一句");
  assert.match(found.line, /「amount」有 15 格是「像数字的文本」（抽样 30 行）/);
  assert.match(found.line, /合计会算不出来/);
  // 能点：筛出那一列等于这个写法的那批行。
  assert.equal(locateClause(found), "amount=¥1,234.00");
});

test("no sample means no claim about number-like text", () => {
  const findings = healthFindings([column({ name: "amount" })], []);
  assert.equal(findings.some((f) => f.kind === "text-number"), false, "没抽样就不许说");
});

// 只列查到的东西，会被读成「其余都没问题」。所以「不查什么」必须和发现出现在同一个块里。
test("what is not checked is said out loud, next to the findings", async () => {
  const { healthCoverageNote, HEALTH_NOT_CHECKED } = await import("../src/lib/health.ts");
  const note = healthCoverageNote();
  assert.ok(note, "有不查的项目就必须给出这句话");
  assert.match(note, /体检不查/);
  for (const item of HEALTH_NOT_CHECKED) assert.ok(note.includes(item), `漏了「${item}」`);
  assert.match(note, /日期写法混杂/);
  // 前后空格/全角已经会查了，就不该再挂在「不查」清单里——清单必须跟着实现走。
  assert.equal(/全角/.test(note), false, "已经会查的项不该仍列在「不查」里");
  // 面板也要真的渲染它，不能只有文档里写着。
  const panel = (await import("node:fs")).readFileSync(
    new URL("../src/components/StatsPanel.tsx", import.meta.url),
    "utf8",
  );
  assert.match(panel, /health-coverage/, "面板里没有渲染这句");
});

// 复制和导出都必须有回执。这个面板原来十处动作点了毫无动静，用户不确定到底复制了没有——
// 与「统计某一列」那种静默无反应同源。守卫：面板里除了 copyWithHint 内部那一处，不许再有裸 writeText。
test("every copy in the panel reports back", async () => {
  const source = (await import("node:fs")).readFileSync(
    new URL("../src/components/StatsPanel.tsx", import.meta.url),
    "utf8",
  );
  // 只允许 helper 里那一处调用；任何别处裸调 writeText 都会让按钮静默无回执。
  const calls = source.split("\n").filter((line) => line.includes("navigator.clipboard?.writeText"));
  assert.equal(calls.length, 1, `writeText 应只剩 helper 里一处，实际 ${calls.length} 处`);
  assert.match(source, /copy-hint/, "没有渲染回执的位置");
  assert.match(source, /showHint/, "导出没有回执");
});

// 这个面板里的动作只有两种：写剪贴板，或把 Blob 交给浏览器下载。后者常被误会成「写进服务目录」（csvx 其他导出确实会写），
// 所以回执必须说清去哪了——否则用户会去文件夹里找一个不存在的文件。
test("the export says where the file went", async () => {
  const source = (await import("node:fs")).readFileSync(
    new URL("../src/components/StatsPanel.tsx", import.meta.url),
    "utf8",
  );
  assert.match(source, /浏览器下载目录/, "导出回执没说去哪");
  assert.match(source, /没有写进服务目录/, "导出回执没排除误解");
  // 面板不许调用会写盘的服务端接口：它的动作只能读、复制或交给浏览器。
  for (const route of ["PATHS.report", "PATHS.xlsx", "PATHS.export", "PATHS.book", "PATHS.style"]) {
    assert.equal(source.includes(route), false, `面板调用了写盘接口 ${route}`);
  }
});

// 同一件事被写成几种写法（前后空格 / 全角）：分组、去重、VLOOKUP 都会把它拆成两件，而用户看不出哪里不同。
test("a value written several ways becomes a finding you can locate", () => {
  const findings = healthFindings(
    [column({ name: "city" })],
    [],
    [{ column: "city", spellings: 3, rows: 24, value: " paris" }],
  );
  const found = findings.find((f) => f.kind === "variant");
  assert.ok(found, "没有给出写法不一致这一句");
  assert.match(found.line, /「city」有 3 种写法其实是同一个值（前后空格 \/ 全角，共 24 行）/);
  // 后端比较时会 trim，只差空格的那一组筛不出来——点不了就要承认（实测：两种子句返回同一批行）。
  assert.equal(locateClause(found), null, "不许假装能点到那一组");
  assert.match(locateTitle(found), /点不过来/);
});

// 点不了的发现渲染成文字，而不是一个点了没反应的按钮——「沉默的按钮」比没有按钮更糟。
test("a finding with no action is not rendered as a button", async () => {
  const source = (await import("node:fs")).readFileSync(
    new URL("../src/components/StatsPanel.tsx", import.meta.url),
    "utf8",
  );
  assert.match(source, /locateClause\(finding\) \? \(/, "按有无动作分两种渲染");
  assert.match(source, /health-line/, "点不了的用文字");
});

// 整列同一个值是结构，不是问题：否则一批干净表会全判成「看一眼」。
test("a column that is the same value everywhere is not a repetition finding", async () => {
  const { healthFindings } = await import("../src/lib/health.ts");
  const column = { name: "note", rows: 60, nonEmpty: 60, empty: 0, distinct: 1, ragged: 0, numeric: null, top: [["ok", 60]] };
  assert.deepEqual(healthFindings([column]), []);
  // 有一点点变化就不算常量：57/60 是 95%，界内按常量放过；50/60（83%）就要给一句。
  // 注意 distinct 要给足（这一列大体是唯一的），否则会被「分类列不算重复」那条先放过。
  const at95 = { ...column, distinct: 60, top: [["ok", 57], ["diff", 3]] };
  assert.deepEqual(healthFindings([at95]), [], "95% 及以上按常量处理");
  const mostly = { ...column, distinct: 60, top: [["ok", 50], ["diff", 10]] };
  assert.equal(healthFindings([mostly]).length, 1, "83% 仍然算重复要提一句");
});

// 一半以上是空值：这一列做不了结论，应当和列数不齐同级（先处理），而不是「看一眼」。
test("a column that is half empty is as serious as ragged rows", async () => {
  const { healthFindings } = await import("../src/lib/health.ts");
  const half = { name: "city", rows: 60, nonEmpty: 30, empty: 30, distinct: 2, ragged: 0, numeric: null, top: [["Puebla", 30]] };
  const finding = healthFindings([half]).find((entry) => entry.kind === "empty");
  assert.equal(finding.weight, 3, "50% 空值给最高档");
  const light = { ...half, empty: 6 };
  assert.equal(healthFindings([light]).find((entry) => entry.kind === "empty").weight, 2, "10% 空值仍只是提示");
});

// 分类列（少量取值铺满很多行）本来就会重复，那不是问题；重复只在「本该唯一」的列里才算。
test("a categorical column is not a duplicate problem, a repeated key is", async () => {
  const { healthFindings } = await import("../src/lib/health.ts");
  const categorical = { name: "city", rows: 300, nonEmpty: 300, empty: 0, distinct: 9, ragged: 0, numeric: null, top: [["Paris", 60]] };
  assert.deepEqual(healthFindings([categorical]), [], "9 个取值铺满 300 行是正常分类");
  const key = { name: "order_id", rows: 300, nonEmpty: 300, empty: 0, distinct: 290, ragged: 0, numeric: null, top: [["O1001", 4]] };
  const finding = healthFindings([key]).find((entry) => entry.kind === "duplicate");
  assert.ok(finding, "本该唯一的列出现重复，要报");
  assert.equal(finding.weight, 1);
});
