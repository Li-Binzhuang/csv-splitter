// The encoding chip says what the file is, and stays out of the way otherwise.
import test from "node:test";
import assert from "node:assert/strict";
import { encodingBadge, encodingLabel, sheetPathInRoot } from "../src/lib/sourceencoding.ts";

test("UTF-8 is the default and gets no chip", () => {
  for (const value of ["utf-8", "UTF-8", "", undefined]) {
    assert.equal(encodingBadge(value).show, false, String(value));
  }
});

test("a GBK sheet says so, with a reason attached", () => {
  const badge = encodingBadge("gbk");
  assert.equal(badge.show, true);
  assert.equal(badge.text, "GBK");
  assert.match(badge.hint, /按 GBK 解码/);
});

test("labels are readable, and unknown names still show up", () => {
  assert.equal(encodingLabel("utf-16le"), "UTF-16 LE");
  assert.equal(encodingLabel("GBK"), "GBK");
  assert.equal(encodingLabel("koi8-r"), "KOI8-R");
  assert.equal(encodingLabel(""), "");
});

test("a book path becomes the relative path the API accepts", () => {
  const root = "/data/sheets";
  assert.equal(sheetPathInRoot("/data/sheets/gbk.csv", root), "gbk.csv");
  assert.equal(sheetPathInRoot("/data/sheets/nested/a.csv", root), "nested/a.csv");
  // Already relative, outside the root, or empty: leave it alone rather than inventing.
  assert.equal(sheetPathInRoot("gbk.csv", root), "gbk.csv");
  assert.equal(sheetPathInRoot("/elsewhere/gbk.csv", root), "/elsewhere/gbk.csv");
  assert.equal(sheetPathInRoot("", root), "");
  assert.equal(sheetPathInRoot("/data/sheets/", root), "");
});

// A mixed-encoding file decodes to text the codec never produced; the tell is rare radicals,
// private-use characters or U+FFFD, which ordinary Chinese does not contain.
test("mis-decoded text is recognised, ordinary Chinese is not", async () => {
  const { looksMisdecoded, misdecodedHint } = await import("../src/lib/sourceencoding.ts");
  assert.equal(looksMisdecoded("城市,金额"), false);
  assert.equal(looksMisdecoded("paris,10"), false);
  // The classic GBK-read-as-UTF-8 case (鍖椾含) lands in the ordinary CJK block and is NOT claimed:
  // catching it needs a frequency table, and a false alarm on real Chinese would train people to
  // ignore the warning. Only characters a correct decode cannot produce are counted.
  assert.equal(looksMisdecoded("鍖椾含,10"), false);
  assert.equal(looksMisdecoded("城市\uFFFD"), true);
  assert.match(misdecodedHint("城市\uFFFD\uFFFD", "gbk"), /混了两种编码/);
  assert.equal(misdecodedHint("城市,10", "gbk"), "");
});
