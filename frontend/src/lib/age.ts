// 同一段「多久之前」，状态栏和面板里不该有两种读法（12-17 实测：90 分钟时状态栏说
// 「1 小时 30 分前」、面板说「1 小时前」，同一个数字两种说法）。
//
// 所以只留这一处口径，`freshness`（状态栏）与 `footprintReadAt`（面板）都调它。
// 不到一分钟返回空串——「刚刚拿的」说「旧」是噪音，由调用方决定要不要开口。

export const AGE_QUIET_MS = 60_000;

export function relativeAge(ms: number): string {
  if (!Number.isFinite(ms) || ms < AGE_QUIET_MS) return "";
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 60) return `${minutes} 分钟前`;
  if (minutes < 24 * 60) {
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;
    return rest === 0 ? `${hours} 小时前` : `${hours} 小时 ${rest} 分前`;
  }
  return `${Math.floor(minutes / (24 * 60))} 天前`;
}
