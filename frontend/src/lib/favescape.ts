// Escape key behavior for the favourites dialog: confirm when an import
// preview is pending, otherwise close immediately.

import { needsCloseConfirm } from "./favcloseconfirm.ts";

export type EscapeAction = "confirm" | "close";

export function escapeAction(pending: number): EscapeAction {
  return needsCloseConfirm(pending) ? "confirm" : "close";
}

export function escapeHint(): string {
  return "按 Esc 关闭；有待导入时先确认。";
}
