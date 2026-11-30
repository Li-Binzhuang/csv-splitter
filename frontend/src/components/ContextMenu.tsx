import { useEffect } from "react";
import { CELL_MENU } from "../lib/menus";

interface Props {
  menu: { x: number; y: number; row: number; col: number } | null;
  onRun: (id: string) => void;
  onClose: () => void;
}

// Right-click menu for a cell. Same item model as the toolbar, so a feature never
// exists in one place only.
export function ContextMenu({ menu, onRun, onClose }: Props) {
  useEffect(() => {
    if (!menu) return;
    const close = () => onClose();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", onKey);
    };
  }, [menu, onClose]);

  if (!menu) return null;
  return (
    <ul
      className="context-menu"
      style={{ left: menu.x, top: menu.y }}
      onMouseDown={(event) => event.stopPropagation()}
    >
      {CELL_MENU.map((item) => (
        <li key={item.id}>
          <button
            onClick={() => {
              onRun(item.id);
            }}
          >
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  );
}
