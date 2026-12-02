// The notice bar used to sit there until the next action. A line saying "已复制" does not
// need to outlive the task; a line carrying 撤销 must never vanish before it is read.

export interface NoticeFacts {
  /** The notice carries an undo button. */
  hasUndo: boolean;
  /** It reports a failure. */
  isError: boolean;
  /** A long operation is running; its notice is progress, not history. */
  busy: boolean;
}

export interface NoticeLife {
  /** Milliseconds before it fades, or null when it must wait for the user. */
  autoDismissMs: number | null;
  /** Whether a × is offered. Always true: a stuck line is worse than a dismissed one. */
  closable: boolean;
}

import { NOTICE_MS } from "./notice.ts";

/** The fade length lives with the notice bar itself; this only decides *whether* to fade. */
export const NOTICE_FADE_MS = NOTICE_MS;

export function noticeLife(facts: NoticeFacts): NoticeLife {
  if (facts.isError) return { autoDismissMs: null, closable: true };
  // An undo the user has not decided on yet: leaving early takes the choice away.
  if (facts.hasUndo) return { autoDismissMs: null, closable: true };
  if (facts.busy) return { autoDismissMs: null, closable: true };
  return { autoDismissMs: NOTICE_FADE_MS, closable: true };
}

/** A timer started for an older notice must not clear a newer one. */
export function stillCurrent(scheduled: string, current: string): boolean {
  return scheduled === current && current !== "";
}
