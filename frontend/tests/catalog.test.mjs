// Catalog helpers: counting the contract and grouping operations by effect.
import test from "node:test";
import assert from "node:assert/strict";
import { groupOperations, summarizeSpec } from "../src/lib/catalog.ts";

const spec = {
  version: "4.2.0",
  cors: true,
  etag: true,
  reads: ["/health", "/rows", "/export"],
  writes: ["POST /edit", "POST /validate"],
  pathRequired: ["/rows", "/export"],
  limits: { rowsPerRequest: 5000, queryRows: 10000, querySeconds: 10 },
  params: { "/rows": ["path", "start"], "/export": ["path"] },
  fields: {},
};

test("counts come from the document itself", () => {
  assert.deepEqual(summarizeSpec(spec), {
    reads: 3,
    writes: 2,
    pathRequired: 2,
    params: 2,
    rowsPerRequest: 5000,
  });
});

test("operations group by their effect string", () => {
  const groups = groupOperations({
    version: "4.2.0",
    operations: [
      { name: "split", effect: "write", summary: "", input: "", output: "" },
      { name: "export", effect: "read", summary: "", input: "", output: "" },
      { name: "convert", effect: "write", summary: "", input: "", output: "" },
    ],
    errorCodes: [],
  });
  assert.equal(groups.length, 2);
  assert.equal(groups[0].effect, "write");
  assert.equal(groups[0].items.length, 2);
  assert.equal(groups[1].effect, "read");
});
