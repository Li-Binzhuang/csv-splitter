// Sort note title appears only with a note.
import test from 'node:test';
import assert from 'node:assert/strict';
import { emptySortParagraphCount, emptySortTitle, emptySortTitleCount } from '../src/lib/favemptytitle.ts';

test('sort note carries a title prefix', () => {
  assert.equal(emptySortTitle(), '排序说明');
  assert.equal(emptySortTitleCount('排序保持不变：按名称 A→Z。'), 1);
  assert.equal(emptySortTitleCount(''), 0);
});

test("sort note occupies its own paragraph", () => {
  assert.equal(emptySortParagraphCount("排序保持不变：按名称 A→Z。"), 1);
  assert.equal(emptySortParagraphCount(""), 0);
});
