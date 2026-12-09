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

// `cell()` hand-builds its query string. perform() used to append `?` unconditionally, so the
// last value arrived with a stray question mark (`col=city?`) and the backend answered
// "column not found" — a whole feature dead behind one character.
test("an endpoint that carries its own query is not given a second separator", () => {
  const calls = [];
  const original = globalThis.fetch;
  globalThis.fetch = async (url) => {
    calls.push(String(url));
    return new Response(JSON.stringify({ row: 1, column: "city", value: "paris" }), {
      status: 200,
      headers: { "content-type": "application/json" },
    });
  };
  return import("../src/lib/api.ts")
    .then(async (api) => {
      api.setApiBase?.("http://127.0.0.1:1");
      await api.cell("i.csv", 1, "city");
    })
    .finally(() => {
      globalThis.fetch = original;
    })
    .then(() => {
      assert.equal(calls.length, 1, calls.join("\n"));
      assert.ok(!calls[0].endsWith("?"), `trailing separator: ${calls[0]}`);
      assert.match(calls[0], /col=city$/);
    });
});

// Hand-built query strings are how the stray '?' bug got in: one call site assembled the URL
// itself while perform() added another separator. All requests now go through params.
test("api.ts never assembles a query string by hand", async () => {
  const { readFileSync } = await import("node:fs");
  const source = readFileSync(new URL("../src/lib/api.ts", import.meta.url), "utf8");
  const offenders = [...source.matchAll(/request\(`\$\{PATHS\.[a-zA-Z]+\}\?/g)].map((m) => m[0]);
  assert.deepEqual(offenders, []);
});
