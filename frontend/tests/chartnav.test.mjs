// Chart history: push keeps one item per click, undo pops, labels.
import test from "node:test";
import assert from "node:assert/strict";
import { clearClickNotice, clearClicks, clickLabel, historySummary, pushClick, undoClick, undoClickNotice } from "../src/lib/chartnav.ts";

test("chart click history keeps count equal to clicks", () => {
  let history = [];
  for (const value of ["A", "B", "C"]) {
    history = pushClick(history, { chart: "城市", column: "city", value, drill: false });
  }
  assert.equal(history.length, 3);
  assert.equal(historySummary(history), "点击历史 3");
  assert.equal(clickLabel(history[1]), "城市 · B");
  history = undoClick(history);
  assert.equal(history.length, 2);
  assert.equal(history.at(-1).value, "B");
  const many = Array.from({ length: 25 }, (_, index) => ({ chart: "", column: "c", value: String(index), drill: false }));
  assert.equal(pushClick(many, { chart: "", column: "c", value: "last", drill: true }).length, 20);
  assert.match(clickLabel({ chart: "", column: "c", value: "X", drill: true }), /下钻/);
});

test("chart click history can be cleared", () => {
  let history = [];
  for (const value of ["100", "200", "300"]) {
    history = pushClick(history, { chart: "sales", column: "city", value, drill: false });
  }
  assert.equal(history.length, 3);
  assert.equal(clearClickNotice(history.length), "已清除 3 条点击历史");
  assert.deepEqual(clearClicks(history), []);
  assert.equal(historySummary(clearClicks(history)), "点击历史 0");
});

test("undo names the clicked point", () => {
  const click = { chart: "sales", column: "city", value: "Puebla", drill: false };
  assert.equal(undoClickNotice(click), "已撤销：sales · Puebla");
  assert.equal(undoClickNotice(null), "没有可撤销的点击");
});

test("the board header only shows controls that can be used", async () => {
  const { boardHead } = await import("../src/lib/chartnav.ts");
  // Starting state on any sheet: no chart, no history, columns known.
  assert.deepEqual(boardHead(0, 0, 7), {
    insert: true,
    historyBadge: false,
    historyActions: false,
    displayToggles: false,
  });
  // A chart exists: display toggles become meaningful, history stays hidden at 0.
  assert.deepEqual(boardHead(2, 0, 7), {
    insert: true,
    historyBadge: false,
    historyActions: false,
    displayToggles: true,
  });
  // After clicking: the counter and its two buttons appear.
  assert.deepEqual(boardHead(1, 3, 7), {
    insert: true,
    historyBadge: true,
    historyActions: true,
    displayToggles: true,
  });
  // No columns (no sheet): nothing to insert into.
  assert.equal(boardHead(0, 0, 0).insert, false);
});
