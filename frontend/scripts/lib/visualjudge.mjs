// Who should update the visual baseline?
//
// A pixel difference on its own says nothing: the same bytes can move because the CSS
// changed, or because the machine rasterised the same CSS differently. The baseline
// already records the stylesheet hash (`build.css`), so the two facts together decide the
// question — and the decision is worth writing down once instead of leaving every run to
// re-derive it from a percentage.
//
// Three verdicts:
//   same    — nothing to do; the baseline still describes the page.
//   suspect — the CSS did not change but the pixels did. Rendering/environment drift
//             (Chrome version, fonts, device pixel ratio): do NOT rebase yet, re-run first.
//   changed — the CSS changed AND the pixels moved. Look at the CSS diff, then decide
//             whether the new pixels are the intended ones.
//
// Pure on purpose: no Chrome, no filesystem, no clock. The E2E script feeds it the hash
// comparison and the pixel ratio; the test file feeds it the cases.

/** The only verdicts callers may switch on. */
export const VERDICTS = Object.freeze(["same", "suspect", "changed"]);

const percent = (ratio) => `${(ratio * 100).toFixed(2)}%`;

/**
 * Compare the baseline's stylesheet hash with the current build and the measured pixel
 * difference.
 *
 * @param {object} input
 * @param {boolean} [input.hasBaseline=true]   is there a baseline image for this state?
 * @param {boolean|null} [input.cssChanged=null] baseline `build.css` !== current hash;
 *   `null` means the baseline predates the hash (or has none), so the cause is unknown.
 * @param {number} [input.ratio=0]             differing pixels / total pixels (0..1).
 * @param {number} [input.tolerance=0.001]     ratio at or below this is "pixels match".
 * @returns {{verdict: "same"|"suspect"|"changed", state: string, reason: string,
 *   advice: string, cssChanged: boolean|null, pixelsMoved: boolean,
 *   ratio: number, tolerance: number}}
 */
export function judgeVisual({ hasBaseline = true, cssChanged = null, ratio = 0, tolerance = 0.001 } = {}) {
  // A tolerance that cannot be a fraction is no tolerance at all; a ratio that is not a
  // number is treated as "everything differs" so the conservative verdict wins.
  const limit = Number.isFinite(tolerance) && tolerance >= 0 ? tolerance : 0;
  const measured = Number.isFinite(ratio) && ratio >= 0 ? ratio : 1;
  const pixelsMoved = measured > limit;
  const css = cssChanged === true ? true : cssChanged === false ? false : null;
  const base = { cssChanged: css, pixelsMoved, ratio: measured, tolerance: limit };

  if (!hasBaseline) {
    return {
      verdict: "suspect",
      state: "no-baseline",
      reason: "该状态没有基线，无法判断像素差异属于样式变化还是渲染漂移",
      advice: "先确认页面本身正常，再运行 --update 建立基线；不要在没有基线时臆断「样式没变」",
      ...base,
    };
  }

  if (!pixelsMoved) {
    return {
      verdict: "same",
      state: css === true ? "css-changed-pixels-same" : css === null ? "pixels-same-unknown-css" : "unchanged",
      reason:
        css === true
          ? `样式包变了但像素未动（差异 ${percent(measured)} ≤ ${percent(limit)}），当前基线仍然准确`
          : css === null
            ? `像素一致（差异 ${percent(measured)} ≤ ${percent(limit)}），但基线没有记录 CSS 哈希`
            : `CSS 与像素均未变（差异 ${percent(measured)} ≤ ${percent(limit)}）`,
      advice:
        css === true
          ? "无需操作；如想把新构建记进基线，可选择性运行 --update"
          : css === null
            ? "可选：运行 --update 补记 CSS 哈希，让下次差异能归因"
            : "无需操作",
      ...base,
    };
  }

  if (css === null) {
    return {
      verdict: "suspect",
      state: "pixels-moved-unknown-css",
      reason: `像素变了（${percent(measured)} > ${percent(limit)}），但基线没有记录 CSS 哈希，无法判断是样式还是渲染漂移`,
      advice: "先别更新基线：确认页面无误后运行 --update 重定一次，把 CSS 哈希记进去",
      ...base,
    };
  }

  if (css === false) {
    return {
      verdict: "suspect",
      state: "css-unchanged-pixels-moved",
      reason: `CSS 未变而像素变了（差异 ${percent(measured)} > ${percent(limit)}）——可能是渲染/环境漂移，不要急着更新基线`,
      advice:
        "重跑一次确认可复现；再对比 Chrome 版本、平台与 deviceScaleFactor（字体抗锯齿不可移植），" +
        "只有确认是预期的视觉变化才 --update",
      ...base,
    };
  }

  return {
    verdict: "changed",
    state: "css-changed-pixels-moved",
    reason: `样式变了，像素也随之变化（差异 ${percent(measured)} > ${percent(limit)}）`,
    advice: "先看 CSS diff，确认新像素是预期的样子，再决定是否运行 --update 重定基线",
    ...base,
  };
}
