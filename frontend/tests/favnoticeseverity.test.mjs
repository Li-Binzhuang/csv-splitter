// Success and failure use distinct classes.
import test from "node:test";
import assert from "node:assert/strict";
import { favNoticeClass, favSeverity, severityCount } from "../src/lib/favnoticeseverity.ts";

test("notices split into success and error classes", () => {
  assert.equal(favSeverity(false), "success");
  assert.equal(favSeverity(true), "error");
  assert.equal(favNoticeClass(false), "hint");
  assert.equal(favNoticeClass(true), "error");
  assert.equal(severityCount(), 2);
});
