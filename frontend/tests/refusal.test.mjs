// One parser for every refusal body. Three surfaces used to do this by hand and each got a
// different piece wrong: 422-only reading, 404-only mapping, and printing the JSON.
import test from "node:test";
import assert from "node:assert/strict";
import { refusalParts, refusalIsMissingFile } from "../src/lib/refusal.ts";

test("a JSON refusal becomes a sentence and a hint", () => {
  const body = JSON.stringify({
    error: "no such file inside the served directory",
    hint: "pass path=<relative path inside the served directory>",
  });
  const parts = refusalParts(400, body);
  assert.equal(parts.parsed, true);
  assert.match(parts.message, /文件不在服务目录/);
  // The backend's hint is written for a terminal; once the message itself is translated, an
  // English "pass path=<…>" after an em dash reads like a leak, so it is dropped on purpose.
  assert.equal(parts.hint, "");
  assert.doesNotMatch(parts.message, /\{/);
});

test("the backend's own error: prefix is not part of the sentence", () => {
  const parts = refusalParts(422, JSON.stringify({ error: 'error: unknown report section "nope"' }));
  assert.match(parts.message, /unknown report section/);
  assert.doesNotMatch(parts.message, /^error:/);
});

test("a non-JSON body is kept as trimmed text", () => {
  const parts = refusalParts(502, "  <html>Bad Gateway</html>  ");
  assert.equal(parts.parsed, false);
  assert.equal(parts.message, "<html>Bad Gateway</html>");
});

test("the missing-file signal is read from the body, whatever the status", () => {
  assert.equal(refusalIsMissingFile('{"error":"no such file inside the served directory"}'), true);
  assert.equal(refusalIsMissingFile('{"error":"no such file inside the served directory","parameter":"path"}'), true);
  assert.equal(refusalIsMissingFile('{"error":"蛋疼"}'), false);
});
