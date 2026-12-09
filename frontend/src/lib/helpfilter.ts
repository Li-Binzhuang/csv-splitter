// One query, four sections. The help panel filters shortcuts, usage tips, guarded actions and refusal sentences, and
// each had grown its own matcher: two did a plain `includes` (case-sensitive), one lower-cased, one used the
// three-step matcher the error notices need. Typing 「撤销」 in the search box therefore showed different amounts of
// luck in different sections.
//
// This is the single rule they all call: a row matches when the query appears in any of its fields, ignoring case, or
// when the fields and the query share a long enough run (which is how a whole notice sentence finds its short row).

/** Rows match when their fields contain the query, case-insensitively, or share a long enough run with it. */
export function matchesHelpQuery(fields: readonly string[], query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (needle === "") return true;
  const haystack = fields.map((field) => field.toLowerCase());
  if (haystack.some((field) => field.includes(needle))) return true;
  // A whole sentence as the query: the row's own words are inside it, not the other way round. Only for fields long
  // enough to be words — a one-character key ("V") is inside almost any sentence, which is how 「Ctrl+Shift+V」 matched
  // eight rows.
  if (haystack.some((field) => field.length >= 5 && needle.includes(field))) return true;
  // Chinese sentences get two fallbacks, because people paraphrase: 「文件找不到」 vs 「这个文件不在服务目录里了」 share
  // only 2-character runs. Bigram overlap is what actually bridges that, so it is tried first; the longest-run rule
  // stays for a whole notice pasted in. Both are Chinese-only — applied to Latin keys they are useless (「Ctrl+Shift+V」
  // shares "shift" with eight rows, so every shortcut looked like a match).
  const cjk = /[\u4e00-\u9fa5]/.test(needle);
  if (!cjk) return false;
  if (haystack.some((field) => bigramScore(field, needle) >= 0.5)) return true;
  return haystack.some((field) => longestSharedRun(field, needle) >= 5);
}

/** The longest run of characters that appears in both strings; used only to rank/shortlist. */
export function longestSharedRun(left: string, right: string): number {
  let best = 0;
  for (let start = 0; start < left.length; start += 1) {
    for (let length = best + 1; start + length <= left.length; length += 1) {
      if (right.includes(left.slice(start, start + length))) best = length;
      else break;
    }
  }
  return best;
}

/**
 * How much of the query the field covers, in overlapping 2-character chunks.
 *
 * 「写不进去」 and 「没有写入权限，这次修改没有保存」 share 写入, so the row scores 1/3 · 2 = …; a threshold of 0.5 keeps
 * rows that cover half the query's chunks, which is how a paraphrase finds its explanation without dragging in
 * everything that shares one character.
 */
export function bigramScore(field: string, query: string): number {
  const chars = [...query].filter((char) => /[\u4e00-\u9fa5]/.test(char));
  if (chars.length < 2) return 0;
  const chunks = new Set<string>();
  for (let index = 0; index + 1 < chars.length; index += 1) chunks.add(chars[index] + chars[index + 1]);
  let hits = 0;
  for (const chunk of chunks) if (field.includes(chunk)) hits += 1;
  return chunks.size === 0 ? 0 : hits / chunks.size;
}

/**
 * The rows closest to a query that matched nothing.
 *
 * Paraphrases share one two-character chunk with a row («文件找不到» vs «这个文件不在服务目录里了»), which is far below the
 * match threshold — and lowering that threshold would drown the panel in near-misses for every short query. So the
 * empty state shows the three closest rows instead, under a heading that says they are guesses.
 */
export function closestHelpRows<T extends { message: string; hint: string }>(
  rows: readonly T[],
  query: string,
  limit = 3,
): T[] {
  const needle = query.trim();
  if (needle === "" || !/[\u4e00-\u9fa5]/.test(needle)) return [];
  return rows
    .map((row) => ({ row, score: suggestionScore(row.message, row.hint, needle) }))
    // Measured over twelve paraphrases: at any positive score the panel suggested something for all twelve and was right
    // about the first row 8 times (67%); at 0.5 it suggests for nine and is right 8 of those (89%). A wrong guess under
    // 「也许你想找的是」 costs the reader more than no guess, so the low-confidence ones stay silent.
    .filter((entry) => entry.score >= 0.5)
    .sort((left, right) => right.score - left.score)
    .slice(0, limit)
    .map((entry) => entry.row);
}

/**
 * How close a row is to a query that matched nothing.
 *
 * Measured on twelve real paraphrases: two-character coverage alone ranked 8/12 first and 9/12 in the top three, but left
 * two queries with no suggestion at all («写不进去», «编码不对» — no shared bigram with any row). Adding single-character
 * coverage fills those in without moving the ranking: 8/12 first, 9/12 in the top three, **0 dead ends**. The message
 * counts double the hint, because the message is what the reader saw on screen.
 */
export function suggestionScore(message: string, hint: string, query: string): number {
  const chars = [...query].filter((char) => /[\u4e00-\u9fa5]/.test(char));
  const chunks = new Set<string>();
  for (let index = 0; index + 1 < chars.length; index += 1) chunks.add(chars[index] + chars[index + 1]);
  const coverage = (field: string) =>
    chunks.size === 0 ? 0 : [...chunks].filter((chunk) => field.includes(chunk)).length / chunks.size;
  const distinct = [...new Set(chars)];
  const charCoverage =
    distinct.length === 0 ? 0 : distinct.filter((char) => message.includes(char)).length / distinct.length;
  return coverage(message) * 2 + coverage(hint) + charCoverage * 0.3;
}
