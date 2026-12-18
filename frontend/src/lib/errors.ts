import { longestSharedRun } from "./helpfilter.ts";

// One place that decides how an API failure reads. The backend already sends a
// precise message; the status adds the *next step* the user needs.

// ApiError is recognised structurally: importing api.ts here would drag the whole
// HTTP client into the pure tests (and Node's ESM cannot resolve the extension).

export interface Failure {
  /** The backend's own words, or a fallback when the request never landed. */
  message: string;
  /** What the user can do about it; empty when nothing is actionable. */
  hint: string;
}

interface ApiFailure {
  message: string;
  status: number;
  endpoint?: string;
  /** The backend's own next step, when the failure carries one. */
  hint?: string;
}

function apiFailure(problem: unknown): ApiFailure | null {
  if (!problem || typeof problem !== "object") return null;
  const candidate = problem as Partial<ApiFailure>;
  if (typeof candidate.status !== "number" || typeof candidate.message !== "string") {
    return null;
  }
  return candidate as ApiFailure;
}

/** `/private/tmp/edge/empty.csv has no header row` → `empty.csv has no header row`. */
export function stripPath(message: string): string {
  return message.replace(/\/(?:[^\s/]+\/)*([^\s/]+)/g, (whole, name: string) =>
    whole.includes("/") && /\.(csv|tsv|xlsx|json|ndjson|txt)$/i.test(name) ? name : whole,
  );
}

/**
 * Backend sentences that reach the notice often enough to be worth saying properly.
 *
 * These are API messages, so the text is part of the contract and the Rust side keeps it;
 * translating here means the contract stays stable and the reader still gets Chinese. Only
 * messages whose *meaning* is grasped without the request are listed — a developer-facing
 * "unknown parameter" stays as it is, because hiding it would make a real integration bug
 * harder to see.
 */
// Catch-all rules. They are consulted *after* KNOWN_MESSAGES, so a specific sentence can never be
// swallowed by a broader one just because of where it sits in the file.
const GENERIC_MESSAGES: { id: string; pattern: RegExp; message: string; hint?: string }[] = [
  {
    // The backend wraps its own failures ("cannot filter: …", "cannot open the sheet: …"). The wrapper is
    // English and the cause is often English too; the honest thing is to say what step failed and keep the
    // cause for whoever reads the log, rather than pretending to translate it.
    id: "wrapped-failure",
    pattern: /^cannot [a-z][a-z ]{2,40}: (.+)$/i,
    message: "这一步没做成",
    hint: "把上面那句细节发给我们，或换一条更小的操作再试",
  },
];

const KNOWN_MESSAGES: { id: string; pattern: RegExp; message: string; hint?: string }[] = [
  {
    // A page whose asset is gone: the frontend was rebuilt under it, or the served directory changed. Reachable from the browser,
    // so it is a reader's sentence rather than a developer's.
    id: "asset-missing",
    pattern: /^no such asset$/i,
    message: "这个资源不在了，页面可能不完整",
    hint: "刷新一次；还不行就确认 csvx serve 的 --web 目录没变",
  },  {
    // The core crate phrases the same situation several ways (rename, split, drop, insert-after): the column the
    // caller named is not in the sheet. One sentence covers them all, because the remedy is identical.
    id: "column-missing",
    pattern: /^cannot [a-z][a-z -]{2,20}: no column '([^']+)'/i,
    message: "表里没有这一列",
    hint: "刷新一下列清单，或先确认表头拼写",
  },
  {
    id: "result-column-missing",
    pattern: /^cannot (?:export|order by) (?:column )?'([^']+)': .*(?:not in this sheet|not an output column)/i,
    message: "这一列在结果里找不到",
    hint: "刷新后重新选列——筛选或改名之后列可能变了",
  },
  {
    // The filter/order expression the backend parsed is not the shape it accepts; the backend's own text lists the
    // shapes, and that part is worth keeping verbatim.
    id: "condition-unparsable",
    pattern: /^cannot parse '([^']+)'; (.+)$/i,
    message: "这个写法看不懂",
    hint: "用「列=值」「列~文本」「列>数字」「列 empty」这几种写法",
  },
  {
    id: "archive-formats-unknown",
    pattern: /^unknown archive format$/i,
    message: "这个归档格式不认识",
    hint: "只支持 CSV 分卷的 ZIP；先用「分卷导出」再打包",
  },
  {
    // A picked column is gone from the sheet (renamed or deleted elsewhere) — reachable from the export dialog
    // with a stale selection, so it is a reader's sentence, not a developer's.
    id: "export-column-missing",
    pattern: /^cannot export unknown column '([^']+)'/i,
    message: "导出的列在表里找不到了",
    hint: "刷新后重新选列——表里的列名可能刚被改过",
  },
  {
    // 429 while several jobs or exports overlap; the UI can produce this simply by clicking twice fast.
    id: "too-many-requests",
    pattern: /^too many requests in flight/i,
    message: "同时进行的请求太多了",
    hint: "等一秒再试——只留一个导出或作业在跑",
  },
  {
    id: "directory-missing",
    pattern: /^no such directory inside the served root$/i,
    message: "这个目录不在了",
    hint: "刷新目录列表再选一次",
  },
  {
    id: "column-missing-named",
    pattern: /^column '([^']+)' is not in this sheet/i,
    message: "表里没有这一列",
    hint: "刷新一下列清单，或先确认表头拼写",
  },
  {
    id: "order-column-missing",
    pattern: /^cannot order by '([^']+)'/i,
    message: "排序用的列不在表里",
    hint: "点表头排序，或在排序设置里重新选列",
  },
  {
    // Undo/redo carry the edit-log stamp they were drawn against. Another window (or the CLI)
    // appended to that log since, so the server refuses with the live stamp — a developer's
    // sentence ("re-read /journal; current stamp is 3f2a…") that names an endpoint nobody
    // outside the codebase has seen. Both 409s below used to reach the reader verbatim.
    id: "journal-changed",
    pattern: /^the journal changed since that stamp$/i,
    message: "这个文件在别的地方又被改过了",
    hint: "看一眼最新的改动，再点一次撤销或重做",
  },
  {
    // Not a conflict of content but of timing: the write lock is still held by the edit that
    // just landed. The CLI's wording differs slightly ("another writer holds {path}; retry in a
    // moment"), and that path is stripped below by the message itself staying English — so match
    // both shapes and keep the reader's next step in their own words.
    id: "journal-locked",
    pattern: /^another writer holds /i,
    message: "另一个窗口正在写这个文件",
    hint: "等这一笔落盘（通常一两秒），再点一次",
  },
  {
    // A write whose `expect` no longer matches: someone (another window, the CLI) changed the cell first.
    // The HTTP status is 409, the body is English, and it used to reach the reader verbatim.
    id: "stale-write",
    pattern: /^the value changed; nothing was written$/i,
    message: "这个格子在别处被改过了，这次的修改没有写入",
    hint: "刷新一下看最新值，再改一次",
  },
  {
    // A browser without a 2D context (some headless setups, or a canvas exhausted by other tabs):
    // the sentence is ours, so it can say what the user can do instead of naming the API.
    id: "canvas-unavailable",
    pattern: /^canvas unavailable$/i,
    message: "这个浏览器没给绘图表面，图表没法导出成图片",
    hint: "换一个浏览器标签页再试，或在图表上右键另存",
  },
  {
    // The journal has nothing to take back. `csvx serve` answers this in Chinese already
    // (`/edit?action=undo` → 409 {"error":"还没有可撤销的改动","hint":"先改一处，再来撤销"}),
    // but only the `error` field reaches the notice — the hint is dropped by the ApiError
    // path, so without this row the reader got the 409 fallback 「刷新一下再看最新值」, which
    // is the opposite of what to do. The CLI's English words stay matched for older servers.
    id: "undo-empty",
    pattern: /^(?:nothing to undo|还没有可撤销的改动)$/i,
    message: "还没有可撤销的改动",
    hint: "先改一处，再来撤销",
  },
  {
    id: "redo-empty",
    pattern: /^(?:nothing to redo|还没有被撤销的改动)$/i,
    message: "还没有被撤销的改动",
    hint: "先撤销一步，再来重做",
  },
  {
    // A write the filesystem refused: the banner used to read `Permission denied (os error 13)`.
    id: "permission-denied",
    pattern: /permission denied \(os error \d+\)/i,
    message: "没有写入权限，这次修改没有保存",
    hint: "换一个保存位置，或让这个文件所在的目录可写后再试",
  },
  {
    id: "disk-full",
    pattern: /no space left on device|os error 28\b/i,
    message: "磁盘空间不足，这次修改没有保存",
    hint: "清理一些空间，或换个磁盘保存后再试",
  },
  {
    id: "file-missing",
    pattern: /no such file inside the served directory/i,
    message: "这个文件不在服务目录里了",
    hint: "可能被移动、改名或删掉：刷新文件列表再选一次",
  },
  {
    id: "save-outside-root",
    pattern: /out must stay inside root/i,
    message: "保存位置必须在这张表所在的目录里",
    hint: "换一个保存位置再试",
  },
  // The batch commands write their refusals for the CLI, and the app shows those strings
  // through job notices and panels. Each one leads with the limit and ends with the action;
  // none of these translations mentions a flag.
  {
    id: "dedupe-over-limit",
    pattern: /more than \d+ distinct rows/i,
    message: "去重后剩下的组合超过了上限",
    hint: "先按某一列去重，或缩小到要处理的那一部分再来一次",
  },
  {
    id: "lookup-keys-over-limit",
    pattern: /reference has more than \d+ keys/i,
    message: "参照表里的键太多，一次查不完",
    hint: "换一张更小的参照表，或先筛选出要匹配的行",
  },
  {
    id: "header-mismatch",
    pattern: /has a different header .*ignore-header/i,
    message: "这张表的表头和当前文件不一致",
    hint: "只想并入表头相同的行就改选文件；确实要直接追加，用「忽略表头」选项",
  },
  {
    id: "group-over-limit",
    pattern: /more than \d+ groups/i,
    message: "分组数超过了上限",
    hint: "换一个取值更少的列来分组，或先加筛选缩小范围",
  },
  {
    id: "pivot-values-over-limit",
    pattern: /more than \d+ distinct values in '[^']*'.*max-columns/i,
    message: "这一列的取值太多，透视会生成太多列",
    hint: "换一个取值更少的列做列字段，或先加筛选",
  },
  {
    id: "pivot-rows-over-limit",
    pattern: /more than \d+ row keys/i,
    message: "透视的行组合太多，一张表放不下",
    hint: "少选几个行字段，或先加筛选缩小范围",
  },
  {
    // `more than 5000 categories in 'city'; raise --max-points or chart a lower-cardinality
    // column` — a chart refusal that names a CLI flag the reader of this screen never saw.
    id: "chart-points-over-limit",
    pattern: /more than (\d+) categories in '([^']+)'/i,
    message: "这一列的不同取值太多了，画不出这么多点",
    hint: "换一个取值更少的列来分组，或先筛选出要画的那一部分",
  },
  {
    // An empty worksheet answers 422 with this line; the generic 422 hint ("现有数据无法满足
    // 这个条件") made an empty sheet sound like a broken filter.
    id: "sheet-empty",
    pattern: /xlsx worksheet has no rows/i,
    message: "这个工作表是空的，还没有数据行",
    hint: "选上方的工作表标签查看别的表，或往这张表里粘贴数据",
  },
  {
    id: "bytes-not-utf8",
    pattern: /is not valid UTF-8/i,
    message: "文件里有不是 UTF-8 的字节",
    hint: "用「转换为 UTF-8」先转码，再打开它",
  },
];

export function describeError(problem: unknown): Failure {
  const api = apiFailure(problem);
  if (api && /no header row|has no header|cannot read header/i.test(api.message)) {
    // A 0-byte file is not "data that cannot satisfy the condition"; it is not a table yet.
    return {
      message: `这个文件没有表头行（${stripPath(api.message).split(" ")[0]}）`,
      hint: "确认它是表格文件，或先用「导入追加…」把表头和数据补进来",
    };
  }
  // Our own throws ("canvas unavailable") carry no status, so they never reached the table: a
  // sentinel written by the frontend is exactly the kind of message we can translate for free.
  if (!api && problem instanceof Error) {
    // Same precedence as the API branch: specific first, catch-alls last. Without the second lookup our own
    // thrown wrappers ("cannot filter: …") fell through to the raw English.
    const known =
      KNOWN_MESSAGES.find((entry) => entry.pattern.test(problem.message)) ??
      GENERIC_MESSAGES.find((entry) => entry.pattern.test(problem.message));
    if (known) return { message: known.message, hint: known.hint ?? "" };
  }
  if (api) {
    const known =
      KNOWN_MESSAGES.find((entry) => entry.pattern.test(api.message)) ??
      GENERIC_MESSAGES.find((entry) => entry.pattern.test(api.message));
    if (known) return { message: known.message, hint: known.hint ?? "" };
    // The server ships a `hint` with its refusals, and several of them are richer than anything
    // this file could guess: the journal-conflict 409 spells out three steps (read the edit log,
    // discard it, or export a copy first) because discarding edits cannot be undone. Until now
    // that whole sentence was thrown away and every unmatched 409 fell to 「刷新一下再看最新值」,
    // which is useless advice for a conflict, an empty stack, or a job that cannot be cancelled.
    // A hint from whoever knows the state beats a guess keyed on the status code.
    if (typeof api.hint === "string" && api.hint.trim() !== "") {
      return { message: api.message, hint: api.hint };
    }
    switch (api.status) {
      case 400:
        return { message: api.message, hint: "检查请求里的字段" };
      case 404:
        return { message: api.message, hint: "文件可能被移动或改名了" };
      case 409:
        // No server hint means the conflict reason is genuinely unknown: say that, so
        // "refresh" does not read as a guess dressed up as an explanation.
        return { message: api.message, hint: "服务端没有说清冲突在哪里；先刷新看最新值，再改一次" };
      case 422:
        // 权限被拒不是「条件不满足」：给一句能照着做的出口，而不是同一句通用 hint。
        return {
          message: api.message,
          hint: api.message.includes("没有权限") ? "检查这个文件的权限，或用文件的所有者账号打开" : "现有数据无法满足这个条件",
        };
      case 504:
        return { message: api.message, hint: "缩小范围，或加上行数上限" };
      default:
        if (api.status >= 500) {
          return { message: api.message, hint: "后端出错了，重试一次" };
        }
        return { message: api.message, hint: "" };
    }
  }
  const text = problem instanceof Error ? problem.message : String(problem);
  // The browser's own words for these four failures are English jargon ("Failed to fetch",
  // "Load failed"). They are the most common errors a user meets, so they get sentences.
  if (/fetch|network|refused|load failed|connection/i.test(text)) {
    return { message: "连不上本地服务", hint: "下面的命令直接复制去终端跑，跑起来点「重试」" };
  }
  if (/abort/i.test(text)) {
    return { message: "已取消", hint: "" };
  }
  if (/unexpected token|json|parse|syntax/i.test(text)) {
    return { message: "后端返回的内容看不懂", hint: "刷新一次；还不行就看服务端日志" };
  }
  // `Error: something` reads as a leak; the message alone is enough.
  return { message: text.replace(/^\w*Error:\s*/, ""), hint: "" };
}

/** "message — hint" for banners, or just the message. */
export function formatError(problem: unknown): string {
  const failure = describeError(problem);
  return failure.hint ? `${failure.message} — ${failure.hint}` : failure.message;
}

/**
 * The refusal sentences, phrased for the help panel: what it means, what to do.
 *
 * Built from the same rules the translator uses, so the help cannot drift from the behaviour — the failure mode
 * this repository keeps hitting (two places describing one thing).
 */
export function refusalHelp(): { id: string; message: string; hint: string }[] {
  return [...KNOWN_MESSAGES, ...GENERIC_MESSAGES]
    .filter((entry) => entry.hint)
    .map((entry) => ({ id: entry.id, message: entry.message, hint: entry.hint ?? "" }));
}


/**
 * Which help rows answer this query.
 *
 * The query is usually a whole notice sentence («这个文件不在服务目录里了 — 可能被移动、改名或删掉：刷新文件列表再选一次»),
 * while the rows are short («这个文件不在服务目录里了»). Plain `includes` cannot bridge that, and an empty result is a
 * dead end right after the reader asked for help. So the match also counts when a row's sentence appears inside the
 * query, or when the two share a long enough run of characters.
 */
export function filterRefusalHelp(
  rows: { id: string; message: string; hint: string }[],
  query: string,
): { id: string; message: string; hint: string }[] {
  const needle = query.trim();
  if (needle === "") return rows;
  const direct = rows.filter((row) => row.message.includes(needle) || row.hint.includes(needle));
  if (direct.length > 0) return direct;
  const inside = rows.filter((row) => needle.includes(row.message));
  if (inside.length > 0) return inside;
  // Last resort: the longest shared run, so a reworded sentence still finds its explanation.
  const scored = rows
    .map((row) => ({
      row,
      score: Math.max(longestSharedRun(needle, row.message), longestSharedRun(needle, row.hint)),
    }))
    .filter((entry) => entry.score >= 5)
    .sort((left, right) => right.score - left.score);
  return scored.length > 0 ? scored.map((entry) => entry.row) : [];
}
