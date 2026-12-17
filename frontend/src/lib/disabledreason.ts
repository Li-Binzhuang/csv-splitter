// 灰按钮也要说理由。
//
// 12-17 体检：全前端 **136 处 `disabled=`**、其中 **100+ 个按钮没有任何 title**。灰着不说话
// 就是**静默拒绝**——用户不知道是「暂时忙」还是「这辈子都不行」。这里只负责把最常见的两种
// 说清楚：正在读/写（暂时）、没有列（确定）。
export function busyReason(busy: boolean): string | undefined {
  return busy
    ? "这张表正在读取或写入；完成时会自己恢复，不用你做什么"
    : undefined;
}

export function columnsReason(columns: number, busy: boolean): string | undefined {
  if (busy) return busyReason(true);
  return columns === 0 ? "这张表还没有可用的列" : undefined;
}
