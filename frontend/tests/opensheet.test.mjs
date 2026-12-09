// The rule this helper encodes was broken twice: navigating to the same URL with only a different hash
// does not reload the document, so the API base written in between never takes effect and every request
// goes to the default port. A test on the sequence is cheaper than remembering.
import test from "node:test";
import assert from "node:assert/strict";
import { openSheet } from "../scripts/lib/opensheet.mjs";

function recorder(rowsAfter = 1) {
  const sent = [];
  const evaluated = [];
  let navigations = 0;
  return {
    sent,
    evaluated,
    cdp: {
      send: async (method, params = {}) => {
        sent.push({ method, params });
        if (method === "Page.navigate") navigations += 1;
        return {};
      },
      evaluate: async (expression) => {
        evaluated.push(expression);
        if (/querySelectorAll\('.grid tbody tr'\)/.test(expression)) {
          return navigations >= 2 ? rowsAfter : 0;
        }
        return "ok";
      },
      delay: async () => {},
    },
  };
}

test("the sheet is opened by a second, distinct navigation after the API base is written", async () => {
  const rec = recorder();
  const rows = await openSheet("http://127.0.0.1:9090", {
    url: "http://127.0.0.1:4173/",
    sheet: "orders.csv",
    cdp: rec.cdp,
  });
  assert.equal(rows, 1);

  const navs = rec.sent.filter((entry) => entry.method === "Page.navigate").map((entry) => entry.params.url);
  assert.equal(navs.length, 2, "two navigations: one to write storage, one to open the sheet");
  assert.match(navs[0], /\?v=/);
  assert.doesNotMatch(navs[0], /#path=/);
  assert.match(navs[1], /#path=orders\.csv/);
  // The whole point: the two URLs differ by more than the fragment.
  assert.notEqual(navs[0].split("#")[0], navs[1].split("#")[0]);
});

test("the API base is written between the two navigations, not before the first", async () => {
  const rec = recorder();
  const order = [];
  const api = {
    send: async (method) => {
      if (method === "Page.navigate") order.push("navigate");
      return {};
    },
    evaluate: async (expression) => {
      if (/csvx\.apiBase/.test(expression)) order.push("setBase");
      if (/grid tbody tr/.test(expression)) return 2;
      return "ok";
    },
    delay: async () => {},
  };
  await openSheet("http://127.0.0.1:9090", { url: "http://127.0.0.1:4173/", sheet: "a.csv", cdp: api });
  assert.deepEqual(order, ["navigate", "setBase", "navigate"]);
  assert.ok(rec);
});

test("a page that never shows rows reports what it reads", async () => {
  const api = {
    send: async () => ({}),
    evaluate: async (expression) =>
      /grid tbody tr/.test(expression) ? 0 : "无法读取目录：cannot reach csvx serve",
    delay: async () => {},
  };
  await assert.rejects(
    openSheet("http://127.0.0.1:1", { url: "http://x/", sheet: "a.csv", cdp: api, attempts: 2 }),
    /cannot reach csvx serve/,
  );
});
