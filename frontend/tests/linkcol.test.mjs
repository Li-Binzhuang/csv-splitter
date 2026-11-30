// URL column detection: http(s) only, row numbers, column discovery.
import test from "node:test";
import assert from "node:assert/strict";
import { isHttpUrl, linkColumns, linkSummary, linksInColumn } from "../src/lib/linkcol.ts";

test("only http(s) URLs count", () => {
  assert.equal(isHttpUrl("https://example.com/a"), true);
  assert.equal(isHttpUrl("http://example.com"), true);
  assert.equal(isHttpUrl("www.example.com"), false);
  assert.equal(isHttpUrl("ftp://example.com"), false);
  assert.equal(isHttpUrl("not a url"), false);
});

test("links keep row positions and columns are discovered", () => {
  const columns = ["id", "site", "note"];
  const rows = [
    ["1", "https://a.example", ""],
    ["2", "plain", "https://b.example"],
    ["3", "https://c.example", "x"],
  ];
  assert.deepEqual(linksInColumn(rows, columns, "site"), [
    { row: 0, url: "https://a.example" },
    { row: 2, url: "https://c.example" },
  ]);
  assert.deepEqual(linkColumns(rows, columns), ["site", "note"]);
  assert.equal(linkSummary(3, 10), "3 个 URL（扫描 10 行）");
});
