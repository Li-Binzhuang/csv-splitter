// 目录级体检：一个目录里十几张表，先处理哪三张？
//
// 单表体检回答「这张表哪里有问题」；这里回答「**一片表里，先看哪几张**」。
// 纯函数：输入每张表的行数与它自己的 findings（来自 lib/health.ts），输出排好序的一行行摘要。
// 不做网络、不做判断依据之外的事——「脏」的定义沿用 health.ts 的 severity 权重，避免两套口径。

import type { Finding } from "./health.ts";

export interface SheetHealth {
  path: string;
  rows: number;
  findings: Finding[];
}

export type Verdict = "fix-first" | "worth-a-look" | "clean";

export interface RankedSheet {
  path: string;
  rows: number;
  /** 脏的程度：所有 finding 的权重之和，越大越先看。 */
  score: number;
  verdict: Verdict;
  /** 最多两条最值得读的句子，给这一行摘要用。 */
  worst: string[];
}

const VERDICT_LABEL: Record<Verdict, string> = {
  "fix-first": "先处理",
  "worth-a-look": "看一眼",
  clean: "没问题",
};

export function verdictLabel(verdict: Verdict): string {
  return VERDICT_LABEL[verdict];
}

/** 三档：有重问题 / 只有提示级问题 / 干净。阈值跟 health.ts 的权重对齐（列数不齐 3、空值 2、重复 1）。 */
export function verdictFor(score: number): Verdict {
  if (score >= 3) return "fix-first";
  if (score > 0) return "worth-a-look";
  return "clean";
}

/**
 * 排序规则：分数高的在前；同分时**行数多的在前**（影响面更大），再按路径字母序保证稳定。
 * `worst` 只取前两条：一行摘要里塞五条等于没摘要。
 */
export function rankSheets(sheets: readonly SheetHealth[]): RankedSheet[] {
  return sheets
    .map((sheet) => {
      const score = sheet.findings.reduce((sum, finding) => sum + finding.weight, 0);
      return {
        path: sheet.path,
        rows: sheet.rows,
        score,
        verdict: verdictFor(score),
        worst: sheet.findings.slice(0, 2).map((finding) => finding.line),
      };
    })
    .sort((a, b) => b.score - a.score || b.rows - a.rows || a.path.localeCompare(b.path));
}

/** 一句话总结整个目录：先处理几张、几张干净。 */
export function folderSummary(ranked: readonly RankedSheet[]): string {
  if (ranked.length === 0) return "这个目录里没有表";
  const fixFirst = ranked.filter((sheet) => sheet.verdict === "fix-first").length;
  const clean = ranked.filter((sheet) => sheet.verdict === "clean").length;
  const parts = [`${ranked.length} 张表`];
  if (fixFirst > 0) parts.push(`${fixFirst} 张要先处理`);
  if (clean > 0) parts.push(`${clean} 张没问题`);
  return parts.join("，");
}

/** 「先处理哪三张」——目录级体检最直接的一句话答案。 */
export function firstThree(ranked: readonly RankedSheet[]): string[] {
  return ranked
    .filter((sheet) => sheet.verdict !== "clean")
    .slice(0, 3)
    .map((sheet) => sheet.path);
}

/**
 * 谁该显示在屏幕上。体检读不出来的表**不能**跟着「读出来的表」一起被藏起来：
 * 一个目录里全是 UTF-16 时读出来的是 0 张，而那张清单原先挂在「读出来的表 > 0」这个分支里，
 * 于是用户只看见一个「开始看」按钮——既看不到那几张表，也没有批量转成 UTF-8 的入口。
 * 读不出来的表正是最需要转码的那些，藏起来等于把它们判了「不存在」。
 */
export interface HealthLayout {
  /**
   * 顶部按钮：还没扫过时是「开始看」；扫过但**一张也没读出来**时是「再看一遍」。
   * 它和底部那个不共存：有排序表时顶部收起来，重扫交给长列表底部的那个（O48）。
   */
  start: boolean;
  /** 顶部按钮的文案：`start` 为真时用。 */
  startLabel: string;
  /** 显示排序表与「全部转成」：只有真读出来表才有排序可谈。 */
  table: boolean;
  /** 显示读不出来的清单：只要有一张读不出来就显示，不管别的表读没读出来。 */
  unreadable: boolean;
  /** 零张能读、N 张看不了时的那句话；其他情况为 null（不额外啰嗦）。 */
  emptyNote: string | null;
  /**
   * 底部长列表下方的「再看一遍」。**与 `start` 互斥**：零张能读时顶部已经有一个，
   * 上下各挂一个用户会以为它们做的是两件事（O48）。
   */
  rescanAtBottom: boolean;
}

export function healthLayout(sheets: readonly SheetHealth[] | null, unreadable: number): HealthLayout {
  const parsed = sheets?.length ?? 0;
  const scanned = sheets !== null;
  const anyUnreadable = unreadable > 0;
  return {
    // 顶部按钮：没扫过叫「开始看」，扫过但零张能读叫「再看一遍」。有表时它收起来（见 rescanAtBottom）。
    start: !scanned || parsed === 0,
    startLabel: scanned && parsed === 0 ? "再看一遍" : "开始看",
    table: scanned && parsed > 0,
    unreadable: anyUnreadable,
    // 扫完了一张表都没有读出来时，只有两种情况：**目录里真的没有 CSV**，或**有但一张都读不出**。
    // 原来只处理后者，前者什么都不显示——点「开始看」之后界面原样不动，像按钮没反应（O47）。
    emptyNote: scanned && parsed === 0
      ? anyUnreadable
        ? `这个目录里 ${unreadable} 张表一张都没读出来（不是不存在，只是读不出列信息）；它们可以直接批量转成 UTF-8`
        : "这个目录里没有 .csv 文件——把表格放进来，再点「再看一遍」"
      : null,
    rescanAtBottom: scanned && parsed > 0,
  };
}
