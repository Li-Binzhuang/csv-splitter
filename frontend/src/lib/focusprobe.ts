// 窗口重新获得焦点时**探一次** `/sheet` 的 stamp：变了就提示「这张表在别处改过了」。
//
// 为什么是「焦点时探一次」而不是定时轮询：轮询是另一件事（12-16 已用「数据 N 分钟前」解决
// 「不知道多旧」），而这一条只回答「在我看别处的时候，这张表被改过吗」。**不自动刷新**——
// 自动刷新会让用户正在看/正在拖的位置跳走，比不刷新更烦；用户自己点「刷新看最新值」才动。

/** 探针节流窗口。
 *
 * 依据（12-16 夜实测，`docs/NIGHT_QUEUE.md`）：
 * - 一次 `/sheet` 探测 **6.1 ms**（12-16 手测）；**12-17 复核更正**：那是**有索引**的数，
 *   无索引的 200k 行表约 21.9 ms（`/sheet` 要数行）；gate 的 `probe-latency` 每次复量（上界 50 ms）；
 * - 用 CDP 交替激活两个标签（各停 700 ms、12 次往返），窗口「变回可见」**每 1.41 s 一次**
 *   （间隔 1409 / 1417 / 1424 ms）；
 * - 不节流时 12 次切换 = 12 次请求；**5 秒节流 = 3 次**，最坏 **≤12 次/分钟 ≈ 75 ms CPU/分钟**。
 */
export const PROBE_THROTTLE_MS = 5_000;

/** 这次焦点事件该不该探：距离上次探测不足窗口就跳过（连切三次只探一次）。 */
export function shouldProbe(now: number, lastProbeAt: number, throttle = PROBE_THROTTLE_MS): boolean {
  if (!Number.isFinite(now) || !Number.isFinite(lastProbeAt)) return false;
  if (lastProbeAt <= 0) return true;
  return now - lastProbeAt >= throttle;
}

/** stamp 变了才算「在别处被改过」；同一份 stamp 不打扰。 */
export function changedElsewhere(known: string | null | undefined, current: string | null | undefined): boolean {
  if (!known || !current) return false; // 不知道基准时不猜
  return known !== current;
}

export function changedElsewhereSentence(): string {
  return "这张表在你不在的时候被别处改过了——现在显示的还是旧值。按「刷新看最新值」重新读一遍。";
}

export function sourceChangedSentence(): string {
  return "这张表的底稿在别处被写过（可能是 Excel 另存/同步工具重写）——现在显示的还是旧内容。按「刷新看最新值」重新读一遍。";
}

export function bothChangedSentence(): string {
  return "这张表在你不在的时候有两处变化：底稿被别处写过（可能是 Excel 另存/同步工具重写），编辑记录也变了。现在显示的还是旧内容——刷新前先确认你在浏览器里未保存的改动。";
}
