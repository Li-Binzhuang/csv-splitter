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

/** 一分钟内不说（刚刷新过就提「旧」等于噪音）；超过一小时按小时说。 */
export const FRESHNESS_THRESHOLD_MS = 60_000;

export function freshness(ageMs: number): Freshness | null {
  if (!Number.isFinite(ageMs) || ageMs < FRESHNESS_THRESHOLD_MS) return null;
  const minutes = Math.floor(ageMs / 60_000);
  const label =
    minutes < 60
      ? `${minutes} 分钟前`
      : `${Math.floor(minutes / 60)} 小时 ${minutes % 60} 分前`;
  return {
    ageMs,
    sentence: `显示的是 ${label}的数据——如果别人也改过这张表，你现在看到的可能是旧的；点旁边的「再看一遍」看最新值。`,
  };
}
