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

/**
 * 「重读回来」时到底滚到哪：两条规则合成一处。
 *
 * 已经写在上面、却一直没人用的那条是 `refreshStart`——原来的行还在就留在原地，行没了才回顶部。
 * 12-18 实测发现组件里直接调 `clampRestoredScroll`，表变短时只把位置夹到新的末尾：读者盯着的
 * 那一行不在了，视野却停在中间任意一行，看不出「表已经变短」。这里把两条规则接起来，规则本身不变。
 */
export function restoredScrollTop(
  saved: number,
  maxScrollable: number,
  savedRow: number,
  totalRows: number,
): number {
  if (!Number.isFinite(saved) || saved <= 0) return 0;
  // 行号只有在原来的那行确实不在了时才归零；夹边仍交给 `clampRestoredScroll`（没有第二个夹法）。
  if (refreshStart(savedRow, totalRows) === 0) return 0;
  return clampRestoredScroll(saved, maxScrollable);
}
