import { useState, type ReactNode } from "react";
import { isCollapsed, loadPanels, savePanels, togglePanel, type PanelId } from "../lib/panels";

interface Props {
  id: PanelId;
  title: string;
  className: string;
  children: ReactNode;
}

// Secondary panels remember whether they were collapsed; the state lives in
// localStorage so a reload does not undo the user's layout.
export function CollapsibleSection({ id, title, className, children }: Props) {
  const [collapsed, setCollapsed] = useState(() => isCollapsed(loadPanels(), id));

  const toggle = () => {
    const next = !collapsed;
    setCollapsed(next);
    savePanels(togglePanel(loadPanels(), id));
  };

  return (
    <section className={className}>
      <header className="section-head">
        <h2>{title}</h2>
        <button className="link-button" onClick={toggle} aria-expanded={!collapsed}>
          {collapsed ? "show" : "hide"}
        </button>
      </header>
      {collapsed ? null : children}
    </section>
  );
}
