// Visual severity for favourites feedback: success vs failure.

export type FavSeverity = "success" | "error";

export function favSeverity(isError: boolean): FavSeverity {
  return isError ? "error" : "success";
}

export function favNoticeClass(isError: boolean): "hint" | "error" {
  return isError ? "error" : "hint";
}

export function severityCount(): number {
  return 2;
}
