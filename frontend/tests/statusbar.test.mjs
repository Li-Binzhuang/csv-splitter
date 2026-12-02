// The row count is a place you can go, not just a number.
import test from "node:test";
import assert from "node:assert/strict";
import { lastRowIndex, rowCountChip } from "../src/lib/statusbar.ts";

test("a big sheet offers the jump and says where it goes", () => {
  const chip = rowCountChip(5_000_000, null);
  assert.equal(chip.text, "共 5,000,000 行");
  assert.equal(chip.clickable, true);
  assert.match(chip.title, /最后一行/);
});

test("a filtered count is still the number you land on", () => {
  const chip = rowCountChip(5_000_000, 625_000);
  assert.equal(chip.text, "已筛选 625,000 行");
  assert.equal(chip.clickable, true);
});

test("nothing to jump to: not a button", () => {
  assert.equal(rowCountChip(0, null).clickable, false);
  assert.equal(rowCountChip(1, null).clickable, false);
  assert.equal(rowCountChip(0, null).title, "没有数据行");
});

test("the last row index is 0-based and refuses empty sheets", () => {
  assert.equal(lastRowIndex(5), 4);
  assert.equal(lastRowIndex(1), null);
  assert.equal(lastRowIndex(0), null);
});
