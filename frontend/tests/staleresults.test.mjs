// 「重新看一遍」不会重跑批量转换，旧结果还留在屏幕上 —— 不写明，它读起来就是这次的新结果。
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const folderHealth = readFileSync(new URL("../src/components/FolderHealthDialog.tsx", import.meta.url), "utf8");
const reportBuilder = readFileSync(new URL("../src/components/ReportBuilderDialog.tsx", import.meta.url), "utf8");

test("重新扫描给旧结果挂上「上一次」的说明，而不是悄悄留着", () => {
  assert.match(folderHealth, /const \[resultsStale, setResultsStale\] = useState\(false\)/);
  assert.match(folderHealth, /if \(results && results\.length > 0\) setResultsStale\(true\)/, "扫描开始时就标记旧结果");
  assert.match(folderHealth, /上一次的结果（目录 \$\{dir\}）：/, "结果标题写明目录与「上一次」");
  assert.match(folderHealth, /不是这次「重新看一遍」的新结果/, "并说清要重新转换得再点按钮");
});

test("重新开始批量转换会把「上一次」的标记清掉", () => {
  assert.match(folderHealth, /setResults\(\[\]\);\n    setResultsStale\(false\);/);
});

test("报表模板的按钮说自己做什么，不冒充刷新数据", () => {
  assert.ok(!reportBuilder.includes("一键刷新"), "旧名字说会刷新数据，实际只是套用模板");
  assert.match(reportBuilder, />\n                  套用模板\n                <\/button>/, "按钮文字只有「套用模板」");
  assert.match(reportBuilder, /title="只把模板套回构建器，不会重新取数；要刷新数据请点「刷新」"/);
});
