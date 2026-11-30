// Shareable view links: build, round-trip, refuse unsafe paths.
import test from "node:test";
import assert from "node:assert/strict";
import { parseShareHash, shareHash, shareUrl } from "../src/lib/shareview.ts";

test("the hash carries path, filter and order", () => {
  const hash = shareHash({ path: "big.csv", where: "city=Puebla", order: "amount:desc" });
  assert.equal(hash, "#path=big.csv&where=city%3DPuebla&order=amount%3Adesc");
  assert.deepEqual(parseShareHash(hash), {
    path: "big.csv",
    where: "city=Puebla",
    order: "amount:desc",
  });
});

test("an unfiltered view round-trips without empty parameters", () => {
  const hash = shareHash({ path: "orders.csv", where: "", order: "" });
  assert.equal(hash, "#path=orders.csv");
  assert.deepEqual(parseShareHash(hash), { path: "orders.csv", where: "", order: "" });
});

test("the full URL replaces an existing hash", () => {
  assert.equal(
    shareUrl("http://127.0.0.1:3080/#path=x.csv", { path: "big.csv", where: "a=b", order: "" }),
    "http://127.0.0.1:3080/#path=big.csv&where=a%3Db",
  );
});

test("bad or unsafe hashes are refused", () => {
  assert.equal(parseShareHash(""), null);
  assert.equal(parseShareHash("#where=city%3DX"), null, "path is required");
  assert.equal(parseShareHash("#path=../etc/passwd"), null);
  assert.equal(parseShareHash("#path=%2Fetc%2Fpasswd"), null);
});
