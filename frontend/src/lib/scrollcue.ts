// A wide sheet can be cut off at the right edge with no sign that more columns exist.
// These two helpers say which edges still hide content, so the grid can show a cue.

export interface OverflowEdges {
  left: boolean;
  right: boolean;
}

/** True when at least this many pixels of content are hidden past the edge. */
export const OVERFLOW_SLACK = 2;

export function overflowEdges(
  scrollLeft: number,
  clientWidth: number,
  scrollWidth: number,
  slack = OVERFLOW_SLACK,
): OverflowEdges {
  if (!Number.isFinite(scrollLeft) || !Number.isFinite(clientWidth) || !Number.isFinite(scrollWidth)) {
    return { left: false, right: false };
  }
  const maxScroll = Math.max(0, scrollWidth - clientWidth);
  if (maxScroll <= slack) return { left: false, right: false };
  const position = Math.min(Math.max(0, scrollLeft), maxScroll);
  return {
    left: position > slack,
    right: position < maxScroll - slack,
  };
}

/** The words shown with the cue; empty when nothing is hidden. */
export function overflowHint(edges: OverflowEdges): string {
  if (edges.right && edges.left) return "左右都还有内容，可用 Shift + 滚轮横向查看";
  if (edges.right) return "右侧还有更多列，向右滚动可查看";
  if (edges.left) return "左侧还有更多列，向左滚动可查看";
  return "";
}
