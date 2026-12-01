// Clipboard failure message.
import test from "node:test";
import assert from "node:assert/strict";
import { clipboardErrorCount, clipboardErrorHint } from "../src/lib/favclipboarderror.ts";

test("clipboard failure has one explanation", () => {
  assert.match(clipboardErrorHint(), /无法写入剪贴板/);
  assert.equal(clipboardErrorCount(), 1);
});
