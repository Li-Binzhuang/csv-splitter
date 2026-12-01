// No-result message includes the query.
import test from 'node:test';
import assert from 'node:assert/strict';
import { noResultMessage, noResultTermCount } from '../src/lib/favnoresult.ts';

test('empty search names the query', () => {
  assert.equal(noResultMessage('ORD'), '没有匹配「ORD」的收藏，换个名称试试。');
  assert.equal(noResultMessage('  '), '没有匹配的收藏。');
  assert.equal(noResultMessage('ORD', 3), '没有匹配「ORD」的收藏，换个名称试试。共 3 条收藏。');
  assert.equal(noResultTermCount('ORD'), 1);
  assert.equal(noResultTermCount(''), 0);
});
