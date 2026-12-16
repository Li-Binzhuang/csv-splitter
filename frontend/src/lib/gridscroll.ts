// 「重读这张表」之后，视野应该回到哪里。
//
// 12-17 实测：用户点「再看一遍」是为了确认状态，结果被弹回第一行——**刷新了数据，也刷新了位置**。
// 位置只有在**原来的行已经不在了**时才该归零；数据没变、只是重读，就该留在原地。
/** 把「回来时要去的位置」夹在可滚动范围内：表变短时浏览器给的最大值会变小。 */
export function clampRestoredScroll(saved: number, maxScrollable: number): number {
  if (!Number.isFinite(saved) || saved <= 0) return 0;
  if (!Number.isFinite(maxScrollable) || maxScrollable <= 0) return 0;
  return Math.min(saved, maxScrollable);
}

export function refreshStart(currentStart: number, totalRows: number): number {
  if (!Number.isFinite(currentStart) || currentStart <= 0) return 0;
  if (!Number.isFinite(totalRows) || totalRows <= 0) return 0;
  return currentStart < totalRows ? currentStart : 0;
}
