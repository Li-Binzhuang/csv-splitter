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

export function describeError(problem: unknown): Failure {
  const api = apiFailure(problem);
  if (api) {
    switch (api.status) {
      case 400:
        return { message: api.message, hint: "check the request fields" };
      case 404:
        return { message: api.message, hint: "the path may have moved" };
      case 409:
        return { message: api.message, hint: "reload to see the newer value" };
      case 422:
        return { message: api.message, hint: "the data cannot satisfy this" };
      case 504:
        return { message: api.message, hint: "narrow the window or add limit=" };
      default:
        if (api.status >= 500) {
          return { message: api.message, hint: "the backend failed; retry" };
        }
        return { message: api.message, hint: "" };
    }
  }
  const text = problem instanceof Error ? problem.message : String(problem);
  // A TypeError with "fetch" is how a browser reports a refused connection.
  if (/fetch|network|refused/i.test(text)) {
    return { message: `serve is not reachable (${text})`, hint: "start csvx serve" };
  }
  return { message: text, hint: "" };
}

/** "message — hint" for banners, or just the message. */
export function formatError(problem: unknown): string {
  const failure = describeError(problem);
  return failure.hint ? `${failure.message} — ${failure.hint}` : failure.message;
}
