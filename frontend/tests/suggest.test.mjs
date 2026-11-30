// Cell suggestions: sampled top values, filtered and capped.
import test from "node:test";
import assert from "node:assert/strict";
import { suggestHint, suggestValues } from "../src/lib/suggest.ts";

test("only the named column contributes, blanks drop, cap applies", () => {
  const columns = [
    { name: "city", top: [["Puebla", 40], ["", 5], ["CDMX", 3]] },
    { name: "amount", top: [["12", 2]] },
  ];
  assert.deepEqual(suggestValues(columns, "city"), ["Puebla", "CDMX"]);
  assert.deepEqual(suggestValues(columns, "missing"), []);
  assert.deepEqual(suggestValues(columns, "city", 1), ["Puebla"]);
  assert.equal(suggestHint(2), "本列 2 个候选（可手输）");
  assert.equal(suggestHint(0), "本列暂无候选");
});
