// Startup pick: a big sheet first, then the remembered file, never an empty grid.
import test from "node:test";
import assert from "node:assert/strict";
import { pickStartFile } from "../src/lib/startup.ts";

test("the mounted big sheet wins when nothing is remembered", () => {
  assert.equal(pickStartFile(["orders.csv", "big.csv", "notes.txt"], [], "."), "big.csv");
});

test("a remembered file in the same folder wins over big.csv", () => {
  const recent = [{ path: "orders.csv", dir: "." }];
  assert.equal(pickStartFile(["orders.csv", "big.csv"], recent, "."), "orders.csv");
  assert.equal(pickStartFile(["orders.csv", "big.csv"], recent, "other"), "big.csv");
});

test("without big.csv any tabular file is opened, then anything", () => {
  assert.equal(pickStartFile(["a.tsv", "b.txt"], [], "."), "a.tsv");
  assert.equal(pickStartFile(["b.txt"], [], "."), "b.txt");
  assert.equal(pickStartFile([], [], "."), null);
});
