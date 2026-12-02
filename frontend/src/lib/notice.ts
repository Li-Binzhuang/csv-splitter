// Transient feedback: one line under the toolbar that clears itself.
//
// The subtle part is *re-showing* the same sentence. React bails out when a state value is
// unchanged, so `setNotice("copied")` twice does not re-run the effect that owns the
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
