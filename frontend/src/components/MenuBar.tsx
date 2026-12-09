import { useEffect, useRef, useState } from "react";
import { MENUS, largestSection, sectionsFor, type MenuItem } from "../lib/menus";

interface Props {
  onCommand: (id: string) => void;
}

// Seven menus, each dropdown split into sections so it never becomes a wall of
// rows. The menu closes on select, on Escape and on a click anywhere outside.
export function MenuBar({ onCommand }: Props) {
  const [open, setOpen] = useState<string | null>(null);
  const barRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (open === null) return;
    const onDown = (event: MouseEvent) => {
      if (barRef.current && !barRef.current.contains(event.target as Node)) setOpen(null);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(null);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const run = (item: MenuItem) => {
    setOpen(null);
    onCommand(item.id);
  };

  return (
    <nav className="menubar" ref={barRef} aria-label="主菜单" data-largest-section={largestSection()}>
      {MENUS.map((menu) => (
        <div className="menu" key={menu.id}>
          <button
            className={open === menu.id ? "menu-button open" : "menu-button"}
            aria-expanded={open === menu.id}
            onClick={() => setOpen(open === menu.id ? null : menu.id)}
          >
            {menu.label}
          </button>
          {open === menu.id ? (
            <div className="menu-list" role="menu">
              {sectionsFor(menu.id).map((group) => (
                <div className="menu-section" key={group.section}>
                  {group.section ? (
                    <div className="menu-section-label" role="presentation">
                      {group.section}
                    </div>
                  ) : null}
                  {group.items.map((item) => (
                    <button
                      key={`${menu.id}-${item.id}-${item.label}`}
                      className={item.disabled ? "menu-item disabled" : "menu-item"}
                      role="menuitem"
                      disabled={item.disabled}
                      aria-disabled={item.disabled || undefined}
                      title={item.disabled ? item.disabledReason : undefined}
                      onClick={() => run(item)}
                    >
                      {item.label}
                      {/* Labels already ending in … ("分卷导出…") must not get a second one. */}
                      {item.kind === "dialog" && !item.label.endsWith("…") ? <em> …</em> : null}
                      {/* Said in the row itself, so a keyboard user hears why it did nothing
                          instead of only finding the reason by hovering the mouse. */}
                      {item.disabled && item.disabledReason ? <em> — {item.disabledReason}</em> : null}
                    </button>
                  ))}
                </div>
              ))}
            </div>
          ) : null}
        </div>
      ))}
    </nav>
  );
}
