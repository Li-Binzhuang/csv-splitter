// 「你看到的是什么时候的数据」——只显示，不轮询、不自动刷新（12-16 决定）。
//
// 实测：另一个标签写了这张表，**已打开的标签盯着 30 秒一次都不变**（`docs/CONCURRENCY_AUDIT.md` 第 5 节）。
// 数据没丢，但「不知道自己看到的是旧的」是最后一类静默——所以这里只做一件事：**把年龄说出来**。

export interface Freshness {
  /** 数据是多久之前取回来的（毫秒）。 */
  ageMs: number;
  /** 被别处改过时用户该做什么。 */
  sentence: string;
}

import { AGE_QUIET_MS, relativeAge } from "./age.ts";

/** 一分钟内不说（刚刷新过就提「旧」等于噪音）；超过一小时按小时说。 */
export const FRESHNESS_THRESHOLD_MS = AGE_QUIET_MS;

export function freshness(ageMs: number): Freshness | null {
  if (!Number.isFinite(ageMs) || ageMs < FRESHNESS_THRESHOLD_MS) return null;
  // 口径只有 `relativeAge` 一处（面板的「读于」用的也是它）。
  const label = relativeAge(ageMs);
  return {
    ageMs,
    sentence: `显示的是 ${label}的数据——如果别人也改过这张表，你现在看到的可能是旧的；点旁边的「再看一遍」看最新值。`,
  };
}
