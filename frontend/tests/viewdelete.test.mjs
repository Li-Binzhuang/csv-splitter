// Named-view deletion confirmation.
import test from "node:test";
import assert from "node:assert/strict";
import { deleteViewDone, deleteViewItemCount, deleteViewPrompt, overwriteItemCount, overwriteViewPrompt } from "../src/lib/viewdelete.ts";

test("delete view asks about one item", () => {
  assert.equal(deleteViewPrompt("Puebla 大额"), "将删除视图「Puebla 大额」，此操作不可撤销。");
  assert.equal(deleteViewItemCount(), 1);
  assert.equal(deleteViewDone("Puebla 大额"), "已删除视图「Puebla 大额」");
});

test("overwrite view asks about one item", () => {
  assert.equal(overwriteItemCount(), 1);
  assert.match(overwriteViewPrompt("Puebla 大额"), /覆盖/);
});
