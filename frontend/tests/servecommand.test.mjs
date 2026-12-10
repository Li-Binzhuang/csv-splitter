// The first screen most people meet is the server they have not started. 「先运行 csvx serve」 is a sentence to retype from
// another window; what they need is the command, on the page, with the address the page will actually use.
import test from "node:test";
import assert from "node:assert/strict";
import { serveInvocation, serveStartedHint } from "../src/lib/servecommand.ts";

test("the command carries a root and the address the page is calling", () => {
  const invocation = serveInvocation("http://127.0.0.1:8808");
  assert.equal(invocation.command, "csvx serve --root . --addr 127.0.0.1:8808");
  assert.equal(invocation.notes.length, 2);
  assert.match(invocation.notes[0], /--root \./);
  assert.match(invocation.notes[1], /8808/);
});

test("a custom address is what the command asks for, not the default", () => {
  // Telling someone to run the command on 8765 while the page waits on another port is how 'it still doesn't work' starts.
  const invocation = serveInvocation("http://10.0.0.5:9999");
  assert.match(invocation.command, /--addr 10\.0\.0\.5:9999/);
  assert.match(serveStartedHint("http://10.0.0.5:9999"), /csvx API on http:\/\/10\.0\.0\.5:9999/);
});

test("a broken address falls back to the documented defaults", () => {
  const invocation = serveInvocation("not a url");
  assert.match(invocation.command, /--addr 127\.0\.0\.1:8765/);
  assert.equal(serveInvocation("http://127.0.0.1:8765", "data").where, "data");
  assert.match(serveInvocation("http://127.0.0.1:8765", "data").command, /--root data/);
});
