// Closing a tab is only dangerous when something was never written.
import test from "node:test";
import assert from "node:assert/strict";
import { closeGuard } from "../src/lib/closeguard.ts";

test("with nothing staged, closing is quiet", () => {
  assert.equal(closeGuard({ name: "big.csv", staged: 0 }).ask, false);
});

test("with a previewed edit, it asks and names the file", () => {
  const guard = closeGuard({ name: "big.csv", staged: 1 });
  assert.equal(guard.ask, true);
  assert.match(guard.question, /big\.csv/);
  assert.match(guard.question, /1 处/);
  assert.match(guard.confirm, /丢弃/);
});

test("it also says what is safe, so the question is not just scary", () => {
  assert.match(closeGuard({ name: "a.csv", staged: 2 }).keeps, /已经提交过的改动/);
});
