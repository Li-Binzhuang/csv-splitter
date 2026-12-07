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

export function describeError(problem: unknown): Failure {
  const api = apiFailure(problem);
  if (api && /no header row|has no header|cannot read header/i.test(api.message)) {
    // A 0-byte file is not "data that cannot satisfy the condition"; it is not a table yet.
    return {
      message: `这个文件没有表头行（${stripPath(api.message).split(" ")[0]}）`,
      hint: "确认它是表格文件，或先用「导入追加…」把表头和数据补进来",
    };
  }
  if (api) {
    switch (api.status) {
      case 400:
        return { message: api.message, hint: "检查请求里的字段" };
      case 404:
        return { message: api.message, hint: "文件可能被移动或改名了" };
      case 409:
        return { message: api.message, hint: "刷新一下再看最新值" };
      case 422:
        return { message: api.message, hint: "现有数据无法满足这个条件" };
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
    return { message: "连不上本地服务", hint: "先运行 csvx serve，再刷新这一页" };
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
