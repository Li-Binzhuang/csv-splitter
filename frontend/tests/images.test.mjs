// Image columns: URL predicate, count and summary.
import test from "node:test";
import assert from "node:assert/strict";
import { IMAGE_COLUMN_KEY, imageCount, imageSummary, isImageUrl, parseImageColumns } from "../src/lib/images.ts";

test("image urls are recognized and counted", () => {
  assert.equal(isImageUrl("https://x.test/a.png"), true);
  assert.equal(isImageUrl("http://x.test/a.jpg?w=2"), true);
  assert.equal(isImageUrl("data:image/png;base64,AAA"), true);
  assert.equal(isImageUrl("https://x.test/page"), false);
  assert.equal(isImageUrl("javascript:alert(1)"), false);
  assert.equal(isImageUrl("photo.jpeg"), false);
  const values = ["https://x.test/a.png", "https://x.test/page", "data:image/gif;base64,R0", "http://x.test/b.webp"];
  assert.equal(imageCount(values), 3);
  assert.equal(imageSummary("pic", 3), "图片列 pic · 3 个缩略图");
  assert.equal(imageSummary("", 0), "未启用图片列");
  assert.deepEqual(parseImageColumns('{"a.csv":"pic"}')["a.csv"], "pic");
  assert.equal(IMAGE_COLUMN_KEY, "csvx.imagecolumn.v1");
});
