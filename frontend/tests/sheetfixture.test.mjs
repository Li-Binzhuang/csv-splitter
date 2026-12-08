import test from "node:test";
import assert from "node:assert/strict";

import {
  BIG_ROWS,
  CITIES,
  HEADER,
  amountAt,
  csvForRows,
  rowsFromArgs,
} from "../scripts/lib/sheetfixture.mjs";

test("the big fixture is the 200,000 rows the export-cap E2E counts", () => {
  const text = csvForRows(BIG_ROWS);
  assert.equal(text.split("\n").filter(Boolean).length, BIG_ROWS + 1);
  assert.equal(text.split("\n")[0], HEADER);
});

test("the same row index is the same amount, so a diff means a real change", () => {
  assert.deepEqual(csvForRows(16), csvForRows(16));
  assert.equal(amountAt(0), amountAt(0));
  assert.notEqual(amountAt(0), amountAt(1));
});

test("amounts stay inside 1..1000 so a sum is a number, not a NaN", () => {
  for (let index = 0; index < 5000; index += 1) {
    const amount = amountAt(index);
    assert.ok(amount >= 1 && amount <= 1000, `amountAt(${index}) = ${amount}`);
  }
});

test("a row names one of the eight cities, cycling in order", () => {
  const rows = csvForRows(CITIES.length * 2 + 1).split("\n").slice(1, -1);
  assert.equal(rows.length, CITIES.length * 2 + 1);
  assert.deepEqual(rows.map((row) => row.split(",")[0]).slice(0, CITIES.length), CITIES);
  assert.equal(rows[CITIES.length].split(",")[0], CITIES[0]);
});

test("a row count that cannot be a sheet is refused, not rounded", () => {
  assert.throws(() => csvForRows(0), /positive integer/);
  assert.throws(() => csvForRows(-3), /positive integer/);
  assert.throws(() => csvForRows(2.5), /positive integer/);
  assert.throws(() => csvForRows(Number.NaN), /positive integer/);
  assert.throws(() => csvForRows(4, []), /at least one city/);
});

test("--rows is read as typed, and a missing or bogus value is named", () => {
  assert.equal(rowsFromArgs(["up"]), 0);
  assert.equal(rowsFromArgs(["up", "--rows", "200000"]), BIG_ROWS);
  assert.throws(() => rowsFromArgs(["up", "--rows"]), /needs a number/);
  assert.throws(() => rowsFromArgs(["up", "--rows", "abc"]), /must be a positive integer/);
  assert.throws(() => rowsFromArgs(["up", "--rows", "0"]), /must be a positive integer/);
});
