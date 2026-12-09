// The backend's report HTML starts with `source: <code>/Users/…/data/orders.csv</code>`.
// That absolute path names the machine it ran on, not anything the reader needs: a user
// opened `orders.csv` in this app and already knows which file it is. Strip the served
// root before showing the report, and let the backend keep writing what it writes.

import { describeError } from "./errors.ts";

/** The directory the report was run from, derived from the source line it prints. */
export function reportRoot(html: string, relativePath: string): string | null {
  const wanted = relativePath.replace(/^\/+/, "");
  if (!wanted) return null;
  for (const match of html.matchAll(/<code>([^<]*)<\/code>/g)) {
    const shown = match[1];
    const cut = shown.lastIndexOf(wanted);
    // Only a path that really ends with this file tells us where the root is.
    if (cut > 0) return shown.slice(0, cut);
  }
  return null;
}

/**
 * Replace the served root wherever it appears, so a report says `orders.csv` (or
 * `data/orders.csv`) instead of the absolute path of the machine that produced it.
 */
export function stripReportRoot(html: string, root: string | null): string {
  if (!root) return html;
  return html.split(root).join("");
}

/**
 * Why the report preview is empty, in one sentence.
 *
 * The panel used to swallow a failed request (`catch(() => setShown(""))`) and show a blank
 * box: no spinner, no message, nothing to tell the reader whether the sheet was empty or the
 * server was down. A preview that cannot load has to say so.
 */
export function reportFailureText(status: number, body: string): string {
  const raw = body.trim().replace(/\s+/g, " ");
  // The body is usually JSON with a sentence inside it. Showing the JSON to a reader is how
  // 「HTTP 400」 grew curly braces: parse it, translate it, and keep the raw text only when it
  // really is prose (an HTML error page, a proxy notice).
  let message = raw.slice(0, 160);
  let hint = "";
  try {
    const parsed = JSON.parse(body) as { error?: string; hint?: string };
    if (parsed.error) {
      // The engineering surface repeats "error:" in the text; the sentence does not need it.
      const cleaned = parsed.error.replace(/^error:\s*/i, "");
      const shown = describeError({ message: cleaned, status });
      message = shown.message;
      hint = parsed.hint ? describeError({ message: parsed.hint, status }).message : "";
    }
  } catch {
    // Not JSON: keep the trimmed text.
  }
  // "Failed to fetch" is the browser's word, not the reader's: the sentence already says
  // the backend could not be reached, so the parenthetical only repeats it in English.
  const jargon = /fetch|network|load failed|connection/i.test(message);
  if (status === 0) {
    return jargon ? "生成报表失败：连不上后端" : `生成报表失败：连不上后端${message ? `（${message}）` : ""}`;
  }
  if (/no such file|不在服务目录/i.test(raw) || status === 404) {
    return "生成报表失败：这张表已经不在原处了，刷新列表后再试";
  }
  if (status === 422) {
    return `生成报表失败：这份报告的写法服务端不接受${message ? `（${message}）` : ""}`;
  }
  return `生成报表失败：HTTP ${status}${message ? `（${message}）` : ""}${hint ? `——${hint}` : ""}`;
}

/**
 * How a report that never comes back is described.
 *
 * The preview had no timeout and no way to stop: a slow report left the panel untouched
 * for as long as the server felt like taking, with nothing to click.
 */
export function reportTimeoutText(seconds: number): string {
  return `生成的报表 ${Math.round(seconds)} 秒还没回来，已放弃这次请求。表很大时先缩小范围（筛选或加行数上限），或稍后重试`;
}

/** How long a spec may take before the panel gives up, in seconds.
 *
 * Measured on a 5,000,000-row sheet (151 MB): summary 0.30–0.33s, columns 0.29s,
 * **quality 8.79–8.82s** — the quality pass scans every column, so a flat 20s budget was only
 * 2.3× its real cost and would fire first on a slower machine or a bigger sheet.
 */
export function reportBudgetSeconds(spec: string): number {
  const name = spec.trim().toLowerCase() || "summary";
  if (name === "quality") return 60;
  return 20;
}
