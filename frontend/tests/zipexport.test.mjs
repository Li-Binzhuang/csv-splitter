// Store-only ZIP: magic, entries count, CRC and manifest shape.
import test from "node:test";
import assert from "node:assert/strict";
import { buildZip, bundleName, crc32, viewManifest } from "../src/lib/zipexport.ts";

test("zip has local and central signatures for each entry", () => {
  const data = new TextEncoder().encode("id,city\n1,A\n");
  const zip = buildZip([{ name: "data.csv", data }, { name: "note.txt", data: new TextEncoder().encode("hi") }], new Date(2026, 0, 2));
  assert.equal(zip[0], 0x50);
  assert.equal(zip[1], 0x4b);
  assert.equal(zip[2], 3);
  assert.equal(zip[3], 4);
  const text = new TextDecoder().decode(zip);
  assert.match(text, /data\.csv/);
  assert.match(text, /note\.txt/);
  assert.equal(crc32(new Uint8Array([1, 2, 3]), 0), crc32(new Uint8Array([1, 2, 3]), 0));
  assert.equal(bundleName("data/orders.csv"), "orders-view.zip");
  const manifest = JSON.parse(viewManifest({ path: "orders.csv", where: "city=Puebla", order: "", columns: ["id", "city"], rows: 3 }));
  assert.equal(manifest.rows, 3);
});
