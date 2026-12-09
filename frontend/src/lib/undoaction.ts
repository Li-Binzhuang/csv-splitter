// The delete confirmation promises "可以用「撤销」恢复" — so the notice afterwards has to
// carry that click. Only journal-backed operations can promise it; the rest say nothing.

export type UndoSubject =
  | "delete-row"
  | "insert-row"
  | "edit-cell"
  | "paste"
  | "replace"
  | "split"
  | "rules"
  | "notes";

export interface UndoOffer {
  /** Text next to the notice, or "" when no undo is offered. */
  label: string;
  /** What the undo will restore, in the same words the action used. */
  describes: string;
}

const OFFERS: Record<UndoSubject, UndoOffer> = {
  "delete-row": { label: "撤销删除", describes: "刚才删掉的那一行" },
  "insert-row": { label: "撤销插入", describes: "刚才插入的空行" },
  "edit-cell": { label: "撤销修改", describes: "刚才改过的单元格" },
  paste: { label: "撤销粘贴", describes: "刚才粘贴的那一块" },
  // A replace writes one journal block, so one undo takes the whole batch back — the same
  // promise the success message already made, now with a button next to it.
  replace: { label: "撤销替换", describes: "刚才替换掉的所有单元格" },
  // Splitting a column is one journalled operation too: the new columns and their values go
  // back together, so the notice can offer the same one-click undo the other writes do.
  split: { label: "撤销分列", describes: "刚才拆出来的列与值" },
  // Not journalled: offering a button that cannot work would be worse than silence.
  rules: { label: "", describes: "" },
  notes: { label: "", describes: "" },
};

export function undoOffer(subject: UndoSubject): UndoOffer {
  return OFFERS[subject];
}

/** True when this class of change leaves a journal entry the UI can undo. */
export function undoAvailable(subject: UndoSubject): boolean {
  return OFFERS[subject].label !== "";
}

/** The sentence shown together with the button, so nobody has to guess what comes back. */
export function undoNotice(subject: UndoSubject, done: string): string {
  const offer = OFFERS[subject];
  return offer.label ? `${done}——点「${offer.label}」可以恢复${offer.describes}` : done;
}
