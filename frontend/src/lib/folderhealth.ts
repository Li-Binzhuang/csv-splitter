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
