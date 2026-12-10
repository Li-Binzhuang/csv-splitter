// `csvx serve` defaults to 8787 while this bundle's default is 8765, so the page opened by --open used to say 「连不上本地服务」 with the
// server running right there. The server now writes <meta name="csvx-api"> into the page it ships, and the page believes it — unless
// the user chose an address, which still wins.
import test from "node:test";
import assert from "node:assert/strict";
import { apiBase } from "../src/lib/api.ts";

function withPage({ meta = null, stored = null }, run) {
  const savedDocument = Object.getOwnPropertyDescriptor(globalThis, "document");
  const savedStorage = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
  Object.defineProperty(globalThis, "document", {
    value: { querySelector: () => (meta === null ? null : { getAttribute: () => meta }) },
    configurable: true,
  });
  Object.defineProperty(globalThis, "localStorage", {
    value: { getItem: () => stored, setItem: () => {} },
    configurable: true,
  });
  try {
    return run();
  } finally {
    if (savedDocument) Object.defineProperty(globalThis, "document", savedDocument);
    else delete globalThis.document;
    if (savedStorage) Object.defineProperty(globalThis, "localStorage", savedStorage);
    else delete globalThis.localStorage;
  }
}

test("the page trusts the server that served it", () => {
  assert.equal(
    withPage({ meta: "http://127.0.0.1:8787" }, apiBase),
    "http://127.0.0.1:8787",
    "没有用户选择时，听服务它的那台",
  );
});

test("a chosen address still wins", () => {
  assert.equal(
    withPage({ meta: "http://127.0.0.1:8787", stored: "http://10.0.0.9:9999" }, apiBase),
    "http://10.0.0.9:9999",
  );
});

test("no hint, no choice: the documented default", () => {
  assert.equal(withPage({ meta: null, stored: null }, apiBase), "http://127.0.0.1:8765");
});
