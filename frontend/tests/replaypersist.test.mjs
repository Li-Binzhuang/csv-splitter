// What survives a reload: the replay payload does, a half-written one does not.
import test from "node:test";
import assert from "node:assert/strict";
import { load, sanitizeReplay } from "../src/lib/activitylog.ts";

function storageWith(entries) {
  return { getItem: () => JSON.stringify(entries) };
}

test("a complete replay survives the round trip", () => {
  const [entry] = load(
    storageWith([
      {
        kind: "filter",
        detail: "筛选 city=Puebla",
        at: 1,
        path: "big.csv",
        replay: { where: "city=Puebla", order: "" },
      },
    ]),
  );
  assert.deepEqual(entry.replay, { where: "city=Puebla", order: "" });
  assert.equal(entry.path, "big.csv");
});

test("a half-written replay is dropped, not left as a dead button", () => {
  const [entry] = load(
    storageWith([{ kind: "filter", detail: "筛选 city=Puebla", at: 1, replay: { where: "city=Puebla" } }]),
  );
  assert.equal(entry.replay, undefined);
});

test("a replay with non-string halves is dropped", () => {
  assert.equal(sanitizeReplay({ where: 1, order: "" }), undefined);
  assert.equal(sanitizeReplay(null), undefined);
  assert.deepEqual(sanitizeReplay({ where: "", order: "amount:desc" }), { where: "", order: "amount:desc" });
});

test("the withdrawn mark and the sheet name survive too", () => {
  const [entry] = load(
    storageWith([{ kind: "edit", detail: "删除第 3 行", at: 1, withdrawnAt: 2, path: "big.csv" }]),
  );
  assert.equal(entry.withdrawnAt, 2);
  assert.equal(entry.path, "big.csv");
});
