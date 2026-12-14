// 「这张表哪里有问题？」——一个读者会问的问题，和「过不过阈值」是两件事。
//
// `/stats` 已经把每列的 ragged / empty / top 算好了（后端采样），`/gate` 判的是「你定的规则过没过」。这里只是把
// 已有的数字整理成三句话，每一句都指向**具体的位置**：行号、列名、值。没有新后端能力，也没有表达式。

import type { ColumnProfile } from "./stats.ts";
import { emptyClause, valueClause } from "./columnmenu.ts";
import type { NumberTextColumn } from "./numbertext.ts";
import type { VariantColumn } from "./variants.ts";

export type FindingKind = "ragged" | "text-number" | "variant" | "empty" | "duplicate";

export interface Finding {
  kind: FindingKind;
  /** 一行话，读者不用解释就能懂。 */
  line: string;
  /** 点进去要定位到的位置；`null` 表示只能指出列，指不到具体行。 */
  column: string | null;
  /** 多出来的行号（`ragged`）或重复值所在行（`duplicate`）；找不到具体行时为空。 */
  row: number | null;
  /** 重复值本身：点了要筛的就是它。 */
  value?: string;
  /** 排序用：问题越严重越大。 */
  weight: number;
}

/** 列数不一致的行：`ragged` 是这一列里「行比表头宽/窄」的记录数。 */
function raggedFinding(columns: ColumnProfile[]): Finding | null {
  const worst = columns.reduce<ColumnProfile | null>(
    (best, column) => (column.ragged > 0 && (!best || column.ragged > best.ragged) ? column : best),
    null,
  );
  if (!worst) return null;
  const total = columns.reduce((sum, column) => sum + column.ragged, 0);
  return {
    kind: "ragged",
    line: `${worst.ragged} 行和表头的列数不一致（各列合计 ${total} 处）`,
    column: worst.name,
    row: null,
    weight: 3,
  };
}

/** 空值最多的那一列。 */
function emptyFinding(columns: ColumnProfile[]): Finding | null {
  const worst = columns.reduce<ColumnProfile | null>(
    (best, column) => (column.empty > 0 && (!best || column.empty > best.empty) ? column : best),
    null,
  );
  if (!worst) return null;
  const share = worst.rows > 0 ? (worst.empty / worst.rows) * 100 : 0;
  return {
    kind: "empty",
    line: `「${worst.name}」有 ${worst.empty} 个空值（${share.toFixed(1)}%）`,
    column: worst.name,
    row: null,
    // 一半以上是空的，这一列已经**不能用来做结论**了，和「列数不齐」一样该先处理；
    // 零星几个空格子只是提示（实测：50% 空的表原来只判「看一眼」，用户会以为不严重）。
    weight: share >= 50 ? 3 : 2,
  };
}

/**
 * 「像数字的文本」：这一列里有 n 格是格式化的数字（货币符号/千分位/欧式逗号）。
 *
 * 排在重复值之前、空值之后：它不会报错，只会让合计**算不出来**，或者只把干净的行加起来得到一个看起来合理的小数字。
 */
function textNumberFinding(columns: NumberTextColumn[]): Finding | null {
  const worst = columns.reduce<NumberTextColumn | null>((best, column) => (!best || column.count > best.count ? column : best), null);
  if (!worst) return null;
  return {
    kind: "text-number",
    line: `「${worst.column}」有 ${worst.count} 格是「像数字的文本」（抽样 ${worst.sampled} 行）——合计会算不出来`,
    column: worst.column,
    row: null,
    value: worst.value,
    weight: 2.5,
  };
}

/**
 * 「同一个值，写法不一样」（前后空格 / 全角 / 连续空格）。
 *
 * 排在最前的问题之一：它会让分组、去重、VLOOKUP 把一件事拆成两件，而用户看不出哪里不同。
 */
function variantFinding(columns: VariantColumn[]): Finding | null {
  const worst = columns.reduce<VariantColumn | null>((best, column) => (!best || column.rows > best.rows ? column : best), null);
  if (!worst) return null;
  return {
    kind: "variant",
    line: `「${worst.column}」有 ${worst.spellings} 种写法其实是同一个值（前后空格 / 全角，共 ${worst.rows} 行）`,
    column: worst.column,
    row: null,
    value: worst.value,
    weight: 2.6,
  };
}

/** 重复最多的值：哪一列、哪个值、出现几次。 */
function duplicateFinding(columns: ColumnProfile[]): Finding | null {
  let best: { column: ColumnProfile; value: string; times: number } | null = null;
  for (const column of columns) {
    for (const [value, times] of column.top ?? []) {
      if (value === "" || times < 2) continue;
      if (!best || times > best.times) best = { column, value, times };
    }
  }
  if (!best) return null;
  const shown = best.value.length > 24 ? `${best.value.slice(0, 24)}…` : best.value;
  // 说清楚「占这一列多少」：一个分类值出现 60 次是正常的，占满 60% 才值得看一眼。判断留给读者，数字我们给全。
  const share = best.column.rows > 0 ? (best.times / best.column.rows) * 100 : 0;
  // 整列都是同一个值（≥95%）不是问题，是**结构**：状态位、导出标记、单一地区都会这样。
  // 不跳过的话，一批干净表会全部判成「看一眼」，干净这一档就永远是空的（实测 17 张干净表全中招）。
  if (share >= 95) return null;
  // 分类列本来就该重复（city 9 个值铺满 300 行），那不是问题；**重复只有在「本该唯一的那一列」出现时才是问题**
  // （订单号、主键重复 = 真的重了）。实测：不加这一条，17 张干净表全被判「看一眼」。
  const distinctShare = best.column.rows > 0 ? best.column.distinct / best.column.rows : 1;
  if (distinctShare < 0.5) return null;
  return {
    kind: "duplicate",
    line: `「${best.column.name}」里「${shown}」出现 ${best.times} 次（占 ${share.toFixed(1)}%）`,
    column: best.column.name,
    row: null,
    value: best.value,
    weight: 1,
  };
}

/**
 * 三句话，按「有多严重」排序；没有问题就是空数组。
 *
 * 顺序是刻意的：列数不齐会让后面每一个数字都不可信，所以排第一；空值影响结论，排第二；重复值只是提示，排第三。
 */
export function healthFindings(
  columns: ColumnProfile[],
  numberText: NumberTextColumn[] = [],
  variants: VariantColumn[] = [],
): Finding[] {
  return [
    raggedFinding(columns),
    emptyFinding(columns),
    textNumberFinding(numberText),
    variantFinding(variants),
    duplicateFinding(columns),
  ]
    .filter((finding): finding is Finding => finding !== null)
    .sort((a, b) => b.weight - a.weight);
}

/**
 * 采样视图的一句边界说明：`/stats` 的采样档案**根本没有 ragged**，所以「列数不齐」这一项没查过。
 *
 * 不说这句话时，界面上「没提到列数不齐」会被读成「列数没问题」——那是假的清白。样本行数一起给出来，
 * 读者才知道自己看到的是前 N 行，而不是整张表。
 */
export function raggedSamplingNote(exact: boolean, sampledRows: number): string | null {
  if (exact) return null;
  if (!Number.isFinite(sampledRows) || sampledRows <= 0) return null;
  return `列数不齐只查了前 ${sampledRows.toLocaleString()} 行样本；全表要点「完整档案」`;
}

/**
 * 体检**不查**什么——写在界面上，而不是只写在文档里。
 *
 * 一个只列出查到的东西的面板会被读成「其余都没问题」。真实脏数据里最常见的两类（日期写法混杂、前后空格与全角）
 * 目前确实没有检查，所以这句话必须出现在同一个块里，而且和 findings 一样显眼。
 */
// 前后空格与全角现在会查了；剩下的这一项是真的没做，界面照样要写明。
export const HEALTH_NOT_CHECKED = ["日期写法混杂（2026-01-01 与 2026/1/1 混在一列）"] as const;

/** 一句话把「没查的」说完；没有待办时返回 `null`。 */
export function healthCoverageNote(): string | null {
  const missing: readonly string[] = HEALTH_NOT_CHECKED;
  if (missing.length === 0) return null;
  return `体检不查：${missing.join("；")}`;
}

/**
 * 点进去要看的那批行，用菜单同款的筛选子句表达。
 *
 * - 空值 → 「这一列为空」
 * - 重复值 → 「这一列等于那个值」
 * - 列数不齐 → 目前没有子句能表达（后端不按行号筛 ragged），返回 `null` 让界面退回到「高亮这一列」，
 *   而不是假装已经定位到行。
 */
export function locateClause(finding: Finding): string | null {
  if (finding.kind === "empty" && finding.column) return emptyClause(finding.column);
  // 「写法不一致」这一句**点不了**：后端解析条件时会 trim 值，所以「只差前后空格」的那一组根本筛不出来
  // （实测：`city= paris` 与 `city=paris` 返回的是同一批 7 行）。假装能点，用户点了会以为看到了那一组。
  if (finding.kind === "variant") return null;
  if ((finding.kind === "duplicate" || finding.kind === "text-number") && finding.column && finding.value !== undefined) {
    return valueClause(finding.column, finding.value);
  }
  return null;
}

/** 按钮的悬停说明：说清点下去会发生什么，包括「做不到」的那一种。 */
export function locateTitle(finding: Finding): string {
  if (finding.kind === "ragged") {
    return "列数不齐的行目前只能靠导出后逐行修：表格视图里筛不出来";
  }
  if (finding.kind === "variant") {
    return "只差前后空格/全角的写法，筛选条件里会被裁成同一个值，所以点不过来；按列排序后相邻行就是它们";
  }
  return finding.column ? `只看「${finding.column}」的这些行` : "定位";
}

/** 有没有任何问题——界面据此决定要不要显示入口。 */
export function hasHealthIssues(columns: ColumnProfile[]): boolean {
  return healthFindings(columns).length > 0;
}
