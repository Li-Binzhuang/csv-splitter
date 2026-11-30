// Error wording: the backend message wins, the status adds the next step.
import test from "node:test";
import assert from "node:assert/strict";
import { describeError, formatError } from "../src/lib/errors.ts";

// Same shape ApiError carries; the helper recognises it structurally.
const ApiError = class extends Error {
  constructor(message, status, endpoint) {
    super(message);
    this.status = status;
    this.endpoint = endpoint;
  }
};

test("status codes map to actionable hints", () => {
  assert.deepEqual(describeError(new ApiError("cell changed", 409, "/edit")), {
    message: "cell changed",
    hint: "reload to see the newer value",
  });
  assert.match(describeError(new ApiError("bad field", 400, "/rows")).hint, /request fields/);
  assert.match(describeError(new ApiError("no such file", 404, "/meta")).hint, /path may have moved/);
  assert.match(describeError(new ApiError("timeout", 504, "/rows")).hint, /narrow the window/);
  assert.match(describeError(new ApiError("boom", 500, "/rows")).hint, /retry/);
});

test("a refused connection reads as serve not reachable", () => {
  const failure = describeError(new TypeError("Failed to fetch"));
  assert.match(failure.message, /serve is not reachable/);
  assert.match(failure.hint, /start csvx serve/);
});

test("unknown errors keep their words and add no hint", () => {
  assert.deepEqual(describeError("weird"), { message: "weird", hint: "" });
});

test("formatError joins message and hint only when there is one", () => {
  assert.equal(formatError(new ApiError("cell changed", 409, "/edit")),
    "cell changed — reload to see the newer value");
  assert.equal(formatError("weird"), "weird");
});
