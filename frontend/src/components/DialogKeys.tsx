import { useEffect, useRef } from "react";
import { dialogInitialFocus, shouldRestoreFocus } from "../lib/focustrap";

/**
 * Keyboard behaviour every dialog owes the user: Esc closes it, the first thing you can
 * type into is already focused, and Tab stays inside instead of wandering into the sheet
 * behind the overlay.
 *
 * It lives in one component so twenty dialogs cannot each get it slightly wrong.
 *
 * Closing also hands focus back to whatever opened the dialog. Without it the keyboard is left on a control that no
 * longer exists (or at the top of the page), so the next Tab starts from the wrong place — the reader has to find the
 * button again every time.
 */
export function DialogKeys({ onClose }: { onClose: () => void }) {
  const host = useRef<HTMLSpanElement | null>(null);

  useEffect(() => {
    const dialog = host.current?.closest(".dialog") as HTMLElement | null;
    if (!dialog) return;
    const openedFrom = document.activeElement as HTMLElement | null;
    // Track focus while the dialog is open: by cleanup time React has already detached the node, so
    // `dialog.contains(document.activeElement)` is false no matter what the reader was doing.
    let focusWasInside = true;
    const onFocusIn = (event: FocusEvent) => {
      focusWasInside = dialog.contains(event.target as Node);
    };

    const focusable = () =>
      Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'input:not([type="hidden"]):not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((node) => node.offsetParent !== null);

    // Land on the first field, else the dialog's main action: the point of opening a dialog is to fill something in, and
    // a button-only dialog should put Enter on its action rather than on whichever button happens to sit first.
    const nodes = focusable();
    const target = dialogInitialFocus(
      nodes.map((node) => ({
        field: /^(INPUT|SELECT|TEXTAREA)$/.test(node.tagName),
        primary: node.hasAttribute("data-primary"),
        enabled: true,
      })),
    );
    if (target >= 0) nodes[target]?.focus();

    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
        return;
      }
      if (event.key !== "Tab") return;
      const nodes = focusable();
      if (nodes.length === 0) return;
      const last = nodes[nodes.length - 1];
      const active = document.activeElement as HTMLElement | null;
      if (!event.shiftKey && active === last) {
        event.preventDefault();
        nodes[0].focus();
      } else if (event.shiftKey && active === nodes[0]) {
        event.preventDefault();
        last.focus();
      }
    };

    document.addEventListener("keydown", onKey);
    document.addEventListener("focusin", onFocusIn);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("focusin", onFocusIn);
      // Only if focus was still inside when it closed: if the reader moved on, that is where they meant to be.
      if (shouldRestoreFocus({ focusWasInside, hasOrigin: Boolean(openedFrom) })) openedFrom?.focus?.();
    };
  }, [onClose]);

  return <span ref={host} hidden />;
}
