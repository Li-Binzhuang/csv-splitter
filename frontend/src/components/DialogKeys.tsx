import { useEffect, useRef } from "react";

/**
 * Keyboard behaviour every dialog owes the user: Esc closes it, the first thing you can
 * type into is already focused, and Tab stays inside instead of wandering into the sheet
 * behind the overlay.
 *
 * It lives in one component so twenty dialogs cannot each get it slightly wrong.
 */
export function DialogKeys({ onClose }: { onClose: () => void }) {
  const host = useRef<HTMLSpanElement | null>(null);

  useEffect(() => {
    const dialog = host.current?.closest(".dialog") as HTMLElement | null;
    if (!dialog) return;

    const focusable = () =>
      Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'input:not([type="hidden"]):not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((node) => node.offsetParent !== null);

    // Land on the first field, not on the close button: the point of opening a dialog is
    // to fill something in.
    const nodes = focusable();
    const firstField = nodes.find((node) => /^(INPUT|SELECT|TEXTAREA)$/.test(node.tagName));
    (firstField ?? nodes[0])?.focus();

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
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);

  return <span ref={host} hidden />;
}
