// 把体检结果交出去。
//
// 体检是给自己看的；真正卡住进度的是「我得告诉同事这表有问题」——截图没人看，口述说不清行数。
// 这里把它压成一段可以直接粘进聊天窗口的话：表名、多少行、几条问题、每条问题指到哪一列，最后一行是「没查什么」。

import type { Finding } from "./health.ts";
import { HEALTH_NOT_CHECKED } from "./health.ts";

export interface HealthReportInput {
  sheet: string;
  rows: number;
  findings: readonly Finding[];
  /** 完整档案才有精确数字；抽样时句子里已经写了样本行数。 */
  exact?: boolean;
}

/** 一行话，粘出去别人就能接着干活。 */
export function healthReport(input: HealthReportInput): string {
  const { sheet, rows, findings } = input;
  const head = `「${sheet}」${rows > 0 ? `${rows.toLocaleString()} 行` : ""}，体检发现 ${findings.length} 处问题：`;
  if (findings.length === 0) {
    return `「${sheet}」${rows > 0 ? `${rows.toLocaleString()} 行` : ""}，体检没发现问题（列数、空值、重复、像数字的文本都看了）`;
  }
  const lines = findings.map((finding, index) => `${index + 1}. ${finding.line}`);
  const tail = HEALTH_NOT_CHECKED.length > 0 ? [`未检查：${HEALTH_NOT_CHECKED.join("；")}`] : [];
  return [head, ...lines, ...tail].join("\n");
}

/** 复制成功后的提示：一句话，说清复制了什么，不要只说「已复制」。 */
export function healthReportCopied(findings: number, sheet: string): string {
  if (findings === 0) return `已复制「${sheet}」的体检结论（没问题）`;
  return `已复制「${sheet}」的体检结论（${findings} 处问题）`;
}
