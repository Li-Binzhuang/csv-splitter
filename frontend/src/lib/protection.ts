// Worksheet protection is a UI lock, not a backend rule: while locked, every
// mutation entry point refuses and says how to unlock. Nothing here writes data.

export const LOCKED_KEY = "csvx.locked.v1";

export interface LockState {
  [path: string]: boolean;
}

export function isLocked(state: LockState, path: string): boolean {
  return state[path] === true;
}

export function toggleLock(state: LockState, path: string): LockState {
  const next: LockState = { ...state };
  if (next[path]) delete next[path];
  else next[path] = true;
  return next;
}

/** Every mutation path asks this before touching the journal. */
export function canMutate(locked: boolean): boolean {
  return !locked;
}

export function lockLabel(locked: boolean): string {
  return locked ? "🔒 locked" : "🔓 unlocked";
}

export function blockedNotice(): string {
  return "this sheet is locked — unlock it from 编辑 → 锁定 / 解锁编辑";
}

export function loadLocked(): LockState {
  try {
    const raw = globalThis.localStorage?.getItem(LOCKED_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const state: LockState = {};
    for (const [path, flag] of Object.entries(parsed as Record<string, unknown>)) {
      if (flag === true) state[path] = true;
    }
    return state;
  } catch {
    return {};
  }
}

export function saveLocked(state: LockState): void {
  try {
    globalThis.localStorage?.setItem(LOCKED_KEY, JSON.stringify(state));
  } catch {
    // Blocked storage must not break the grid.
  }
}
