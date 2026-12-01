// How long copy confirmation text stays visible in the favourites dialog.

export const FAV_NOTICE_MS = 3000;

export function noticeExpired(elapsedMs: number): boolean {
  return elapsedMs >= FAV_NOTICE_MS;
}
