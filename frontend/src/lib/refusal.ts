// Every refusal from the backend arrives as JSON: `{"error": "...", "hint": "..."}`. Three
// surfaces used to parse that by hand, and all three got it wrong in a different way — one only
// read 422, one mapped 404 but not 400, one printed the JSON at the reader. One parser, one
// vocabulary.

import { describeError } from "./errors.ts";

export interface RefusalParts {
  /** The sentence to show, already translated when the backend used a known phrase. */
  message: string;
  /** The next step, when the backend sent one. */
  hint: string;
  /** True when the body was JSON we could read. */
  parsed: boolean;
}

/** Split a refusal body into a sentence and a next step, whichever status carried it. */
export function refusalParts(status: number, body: string): RefusalParts {
  const raw = body.trim().replace(/\s+/g, " ");
  try {
    const parsed = JSON.parse(body) as { error?: string; hint?: string };
    if (parsed.error) {
      // The engineering surface repeats "error:" in the text; a sentence does not need it.
      const cleaned = parsed.error.replace(/^error:\s*/i, "");
      const shown = describeError({ message: cleaned, status });
      // A hint is only worth showing when it says something the message did not. The backend's
      // English hints ("pass path=<…>") are written for a terminal, and appending them to a
      // translated sentence reads like a leak — so keep them only when they translate.
      let hint = "";
      if (parsed.hint) {
        const shownHint = describeError({ message: parsed.hint, status });
        if (shownHint.message !== parsed.hint) hint = shownHint.message;
      }
      return { message: shown.message, hint, parsed: true };
    }
  } catch {
    // Not JSON: an HTML error page or a proxy notice, kept as text.
  }
  return { message: raw.slice(0, 160), hint: "", parsed: false };
}

/** True when the body says the file the caller named is no longer there. */
export function refusalIsMissingFile(body: string): boolean {
  return /no such file|不在服务目录/i.test(body);
}
