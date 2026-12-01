// Source sheet label for the favourites dialog.
import test from "node:test";
import assert from "node:assert/strict";
import { sheetNameFromPath, sourceSheetCount, sourceSheetLabel } from "../src/lib/favsourcename.ts";

test("source sheet label names the active file", () => {
  assert.equal(sheetNameFromPath("data/orders.csv"), "orders.csv");
  assert.equal(sourceSheetLabel("data/orders.csv"), "当前工作表：orders.csv");
  assert.equal(sourceSheetCount("data/orders.csv"), 1);
  assert.equal(sourceSheetCount(""), 0);
});
