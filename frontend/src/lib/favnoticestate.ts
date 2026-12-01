// Success confirmations auto-clear; failure explanations stay until dismissed.

export function shouldAutoClear(isError: boolean): boolean {
  return !isError;
}

export function persistentNoticeCount(isError: boolean): number {
  return isError ? 1 : 0;
}
