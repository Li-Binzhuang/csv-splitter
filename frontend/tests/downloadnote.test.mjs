// Saying which file was handed to the browser, without pretending to know its folder.
import test from "node:test";
import assert from "node:assert/strict";
import { canAnnounce, downloadNote, partFacts } from "../src/lib/downloadnote.ts";

test("the note names the file and says where it usually lands", () => {
  const note = downloadNote({ name: "big.csv" });
  assert.match(note, /big\.csv/);
  assert.match(note, /下载/);
  assert.match(note, /浏览器若问过位置/);
});

test("a split download says which volume it was — the number the dialog shows", () => {
  // exportParts() numbers volumes from 1, so part 1 must stay 第 1 卷.
  assert.match(downloadNote(partFacts(1, 50, "big-part1.csv")), /第 1\/50 卷/);
  assert.match(downloadNote(partFacts(2, 50, "big-part2.csv")), /第 2\/50 卷/);
  assert.match(downloadNote(partFacts(2, 50, "big-part2.csv")), /big-part2\.csv/);
});

test("an unknown name produces no sentence at all", () => {
  assert.equal(downloadNote({ name: "  " }), "");
  assert.equal(canAnnounce(""), false);
  assert.equal(canAnnounce("x.csv"), true);
});

test("the note never claims to know a folder path", () => {
  const note = downloadNote({ name: "a.csv" });
  assert.ok(!note.includes("/Users"), note);
  assert.ok(!/^.*:\/\/.*$/.test(note), note);
});
