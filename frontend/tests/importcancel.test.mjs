// Cancel import clears the three preview fields.
import test from "node:test";
import assert from "node:assert/strict";
import { clearImportDraft, importDraftFields } from "../src/lib/importcancel.ts";

test("cancel import clears pending, filename and error", () => {
  const draft = clearImportDraft();
  assert.deepEqual(draft, { pending: [], fileName: "", error: false });
  assert.equal(importDraftFields().length, 3);
});
