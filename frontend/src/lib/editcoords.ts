// Where an edit would land. A page row is only a file row when nothing reorders the
// view: with a filter or a sort the server sends the real file rows (`rowIds`), so the
// only refusals left are a server too old to send them and a view shape it cannot map.

export interface EditCoordinateState {
  /** The page row has a server-provided file row. */
  mapped: boolean;
  /** A filter clause is active. */
  filtered: boolean;
  /** A sort is active. */
  ordered: boolean;
}

/** What the user can do about a refusal, if anything. */
export type EditCoordinateFix = "reload" | "clear-filter";

export interface EditCoordinateAdvice {
  /** The sentence to show. */
  message: string;
  /** The next step offered as a button; `null` when only prose applies. */
  fix: EditCoordinateFix | null;
}

/**
 * `null` when the edit can be addressed exactly, otherwise what to say and what to offer.
 *
 * A refusal that only explains itself leaves the user stuck; naming the one action that
 * changes the answer turns it into something they can finish.
 */
export function editCoordinateAdvice(state: EditCoordinateState): EditCoordinateAdvice | null {
  if (state.mapped) return null;
  if (!state.filtered && !state.ordered) return null;
  const view = [state.ordered ? "排序" : "", state.filtered ? "筛选" : ""].filter(Boolean).join("+");
  return {
    message: `当前${view}视图拿不到精确文件行，直接改会写错行：先清除${view}，或更新 serve（新版会带上行号）。`,
    fix: "clear-filter",
  };
}

/** The sentence only, for callers that do not render a button. */
export function editCoordinateProblem(state: EditCoordinateState): string | null {
  return editCoordinateAdvice(state)?.message ?? null;
}
