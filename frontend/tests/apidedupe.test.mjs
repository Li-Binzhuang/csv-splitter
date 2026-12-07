// Opening a big sheet asked for `start=0&count=1` twice within two milliseconds: the sheet
// metadata and the row window each want the row count, so the file was read twice. Identical
// GETs already in flight must join the first one.
import test from "node:test";
import assert from "node:assert/strict";

test("two identical row windows in flight are one request", async () => {
  const calls = [];
  const realFetch = globalThis.fetch;
  globalThis.fetch = (url) => {
    calls.push(String(url));
    return new Promise((resolve) => {
      setTimeout(
        () =>
          resolve(
            new Response(JSON.stringify({ rows: [["a"]], total: 1, columns: ["x"] }), {
              status: 200,
              headers: { "content-type": "application/json" },
            }),
          ),
        20,
      );
    });
  };
  try {
    const { rows } = await import(`../src/lib/api.ts?dedupe=${Date.now()}`);
    const [first, second] = await Promise.all([
      rows({ path: "big.csv", start: 0, count: 1 }),
      rows({ path: "big.csv", start: 0, count: 1 }),
    ]);
    assert.equal(calls.length, 1, `expected one request, saw ${calls.length}`);
    assert.deepEqual(first, second);

    // Different windows are different questions and must not be merged.
    await Promise.all([
      rows({ path: "big.csv", start: 0, count: 1 }),
      rows({ path: "big.csv", start: 0, count: 200 }),
    ]);
    assert.equal(calls.length, 3, `expected two more requests, saw ${calls.length - 1}`);
  } finally {
    globalThis.fetch = realFetch;
  }
});
