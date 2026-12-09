// Transient feedback: one line under the toolbar that clears itself.
//
// The subtle part is *re-showing* the same sentence. React bails out when a state value is
// unchanged, so `setNotice("已复制")` twice does not re-run the effect that owns the
// four-second timer — the second message inherits whatever time was left on the first and
// can vanish immediately. Every notice therefore carries a sequence number that always
// moves, and the timer keys on that instead of on the text.

/** How long a plain notice stays before it clears itself. */
export const NOTICE_MS = 4000;

/** `true` when showing `text` should (re)start the countdown. */
export function noticeStartsTimer(text: string): boolean {
  return text !== "";
}

/** The sequence number after showing a notice: always different, even for identical text. */
export function nextNoticeSeq(previous: number): number {
  return previous + 1;
}

/**
 * Does this notice describe a failure?
 *
 * The help panel explains refusals by their sentence, so only a failure is worth a 「这是什么意思」; offering it on
 * 「已写入 1 格」 would send people to a page that has nothing for them.
 */
export function isErrorNotice(text: string): boolean {
  return /失败|错误|没有写入|不在|找不到|不认识|看不懂|太多了|不允许|被改过/.test(text);
}

