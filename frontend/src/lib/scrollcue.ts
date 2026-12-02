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

// The side drawer scrolls on its own; without a cue the panel simply ends mid-sentence and
// the rest looks missing. Vertical is easier to describe than horizontal: say how much is
// left, in screenfuls rather than pixels.
export interface VerticalCue {
  below: boolean;
  above: boolean;
  /** "下方还有约 2 屏" / "上方还有约半屏" / "" */
  hint: string;
}

export function verticalCue(
  scrollTop: number,
  clientHeight: number,
  scrollHeight: number,
  slack = OVERFLOW_SLACK,
): VerticalCue {
  if (
    !Number.isFinite(scrollTop) ||
    !Number.isFinite(clientHeight) ||
    !Number.isFinite(scrollHeight) ||
    clientHeight <= 0
  ) {
    return { below: false, above: false, hint: "" };
  }
  const maxScroll = Math.max(0, scrollHeight - clientHeight);
  if (maxScroll <= slack) return { below: false, above: false, hint: "" };
  const position = Math.min(Math.max(0, scrollTop), maxScroll);
  const below = position < maxScroll - slack;
  const above = position > slack;
  const remaining = maxScroll - position;
  const screens = remaining / clientHeight;
  const parts: string[] = [];
  if (below) {
    parts.push(
      screens >= 1
        ? `下方还有约 ${Math.round(screens)} 屏`
        : "下方还有一点内容",
    );
  }
  if (above) parts.push("上方还有内容");
  return { below, above, hint: parts.join("；") };
}

/**
 * A wide table inside a narrow box (the drawer's column overview, for one) scrolls
 * sideways — but nothing says so until the user happens to try. This is the same
 * verdict the grid's edge arrows use, packaged for a one-line hint.
 */
export function sideScrollHint(scrollLeft: number, clientWidth: number, scrollWidth: number): string {
  const edges = overflowEdges(scrollLeft, clientWidth, scrollWidth);
  if (!edges.left && !edges.right) return "";
  const hidden = Math.max(0, Math.round(scrollWidth - clientWidth));
  return `${overflowHint(edges)}（这张表还有 ${hidden} 像素在框外）`;
}
