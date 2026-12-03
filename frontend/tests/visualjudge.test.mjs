// The baseline-update criterion: CSS hash × pixel ratio → same / suspect / changed.
// Pure function, so every case is a value here instead of a Chrome run.
import test from "node:test";
import assert from "node:assert/strict";

import { judgeVisual, VERDICTS } from "../scripts/lib/visualjudge.mjs";

test("identical CSS and identical pixels → same, nothing to do", () => {
  const result = judgeVisual({ hasBaseline: true, cssChanged: false, ratio: 0 });
  assert.equal(result.verdict, "same");
  assert.equal(result.state, "unchanged");
  assert.equal(result.pixelsMoved, false);
  assert.match(result.reason, /均未变/);
});

test("CSS unchanged but pixels moved → suspect, do not rebase yet", () => {
  const result = judgeVisual({ hasBaseline: true, cssChanged: false, ratio: 0.08 });
  assert.equal(result.verdict, "suspect");
  assert.equal(result.state, "css-unchanged-pixels-moved");
  assert.equal(result.pixelsMoved, true);
  assert.match(result.reason, /CSS 未变而像素变了/);
  assert.match(result.advice, /不要急着更新基线|重跑/);
  assert.match(result.reason, /8\.00%/, "the reason carries the measured ratio");
});

test("CSS changed but pixels identical → same, the baseline still describes the page", () => {
  const result = judgeVisual({ hasBaseline: true, cssChanged: true, ratio: 0.0002 });
  assert.equal(result.verdict, "same");
  assert.equal(result.state, "css-changed-pixels-same");
  assert.match(result.reason, /像素未动/);
  assert.match(result.advice, /--update/);
});

test("CSS changed and pixels moved → changed, look at the CSS diff first", () => {
  const result = judgeVisual({ hasBaseline: true, cssChanged: true, ratio: 0.21 });
  assert.equal(result.verdict, "changed");
  assert.equal(result.state, "css-changed-pixels-moved");
  assert.match(result.reason, /样式变了/);
  assert.match(result.advice, /CSS diff/);
  assert.match(result.advice, /--update/);
});

test("missing baseline → suspect: it cannot be called 'same', and blind rebasing is wrong", () => {
  const result = judgeVisual({ hasBaseline: false, cssChanged: false, ratio: 0 });
  assert.equal(result.verdict, "suspect");
  assert.equal(result.state, "no-baseline");
  assert.match(result.reason, /没有基线/);
  assert.match(result.advice, /--update/);
});

test("baseline without a CSS hash → suspect when pixels moved, cause unknown", () => {
  const result = judgeVisual({ hasBaseline: true, cssChanged: null, ratio: 0.05 });
  assert.equal(result.verdict, "suspect");
  assert.equal(result.state, "pixels-moved-unknown-css");
  assert.equal(result.cssChanged, null);
  assert.match(result.reason, /没有记录 CSS 哈希/);
});

test("baseline without a CSS hash but identical pixels → same, with a hint to record it", () => {
  const result = judgeVisual({ cssChanged: null, ratio: 0 });
  assert.equal(result.verdict, "same");
  assert.equal(result.state, "pixels-same-unknown-css");
  assert.match(result.advice, /--update/);
});

test("the tolerance boundary is inclusive: ratio == tolerance still matches", () => {
  const atLimit = judgeVisual({ cssChanged: false, ratio: 0.001, tolerance: 0.001 });
  assert.equal(atLimit.verdict, "same");
  assert.equal(atLimit.pixelsMoved, false);

  const above = judgeVisual({ cssChanged: false, ratio: 0.0011, tolerance: 0.001 });
  assert.equal(above.verdict, "suspect");
  assert.equal(above.pixelsMoved, true);
});

test("garbage ratios and tolerances fall back to the conservative verdict", () => {
  const nan = judgeVisual({ cssChanged: false, ratio: Number.NaN });
  assert.equal(nan.verdict, "suspect");
  assert.equal(nan.ratio, 1);

  const negative = judgeVisual({ cssChanged: true, ratio: -1, tolerance: Number.NaN });
  assert.equal(negative.verdict, "changed");
  assert.equal(negative.ratio, 1);
  assert.equal(negative.tolerance, 0);

  const missing = judgeVisual();
  assert.equal(missing.verdict, "same");
  assert.equal(missing.tolerance, 0.001);
});

test("every verdict is one of the three contract values and carries advice", () => {
  const cases = [
    { cssChanged: false, ratio: 0 },
    { cssChanged: false, ratio: 0.5 },
    { cssChanged: true, ratio: 0 },
    { cssChanged: true, ratio: 0.5 },
    { hasBaseline: false },
    { cssChanged: null, ratio: 0.5 },
  ];
  for (const input of cases) {
    const result = judgeVisual(input);
    assert.ok(VERDICTS.includes(result.verdict), `unexpected verdict for ${JSON.stringify(input)}`);
    assert.ok(result.reason.length > 0);
    assert.ok(result.advice.length > 0);
    assert.equal(typeof result.pixelsMoved, "boolean");
  }
});

// A baseline is only comparable inside one renderer. The flags matter because they are the
// one difference CDP cannot show: same Chrome, same platform, different rasterisation.
test("a different renderer is named, not silently reused", async () => {
  const { rendererStamp, rendererDrift, rendererDriftText } = await import("../scripts/lib/visualrender.mjs");
  const base = rendererStamp({ chrome: "Chrome/158", platform: "darwin", flags: "--no-sandbox --disable-gpu" });
  assert.deepEqual(rendererDrift(base, base), []);
  assert.deepEqual(rendererDrift(base, { ...base, chrome: "Chrome/159" }), ["chrome"]);
  assert.deepEqual(rendererDrift(base, { ...base, flags: "--no-sandbox" }), ["flags"]);
  assert.deepEqual(rendererDrift(base, { ...base, platform: "linux", flags: "--use-gl=swiftshader" }), ["platform", "flags"]);
  // An empty current value means "this run did not say", not "different".
  assert.deepEqual(rendererDrift(base, { ...base, flags: "" }), []);
  // A baseline with no recorded flags is silent about them, not wrong about them.
  const bare = rendererStamp({ chrome: "Chrome/158", platform: "darwin" });
  assert.deepEqual(rendererDrift(bare, base), []);
  assert.match(rendererDriftText(base, { ...base, flags: "--no-sandbox" }, ["flags"]), /another renderer/);
  assert.equal(rendererDriftText(base, base, []), "");
});
