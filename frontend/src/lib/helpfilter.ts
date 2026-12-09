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
  // The run-based fallback exists for Chinese sentences (a whole notice as the query). Applied to Latin keys it is
  // useless: 「Ctrl+Shift+V」 shares "shift" with eight rows, so every shortcut looked like a match.
  const cjk = /[\u4e00-\u9fa5]/.test(needle);
  return cjk && haystack.some((field) => longestSharedRun(field, needle) >= 5);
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
