// Visible column names: text and label.
import test from "node:test";
import assert from "node:assert/strict";
import { columnNamesCopyLabel, columnNamesText } from "../src/lib/overviewcopy.ts";

test("names join in the given (visible) order", () => {
  assert.equal(columnNamesText([{ name: "city" }, { name: "id" }, { name: "ts" }]), "city, id, ts");
  assert.equal(columnNamesCopyLabel(3), "复制列名清单（3）");
});
