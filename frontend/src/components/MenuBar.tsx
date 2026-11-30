import { useEffect, useRef, useState } from "react";
import { MENUS, type MenuItem } from "../lib/menus";

interface Props {
  onCommand: (id: string) => void;
}

// File/Edit/View/Data/Format: every entry is a button or a dialog. The menu closes
// on select, on Escape and on a click anywhere outside.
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
    <nav className="menubar" ref={barRef}>
      {MENUS.map((menu) => (
        <div className="menu" key={menu.id}>
          <button
            className={open === menu.id ? "menu-button open" : "menu-button"}
            onClick={() => setOpen(open === menu.id ? null : menu.id)}
          >
            {menu.label}
          </button>
          {open === menu.id ? (
            <ul className="menu-list">
              {menu.items.map((item) => (
                <li key={item.id}>
                  <button onClick={() => run(item)}>
                    {item.label}
                    {item.kind === "dialog" ? <em> …</em> : null}
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ))}
    </nav>
  );
}
