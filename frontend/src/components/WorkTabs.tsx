import type { KeyboardEvent } from "react";
import { stepTab, tabAriaLabel, tabSlots, type WorkTab } from "../lib/worktabs";

interface Props {
  tabs: WorkTab[];
  active: string;
  /** Per-path marks: which sheets have a filter, an order or unwritten edits. */
  marks?: Record<string, { label: string; title: string }>;
  onActivate: (path: string) => void;
  onClose: (path: string) => void;
}

// One tab per open workbook: click the label to switch, × to close the tab (the
// file itself is never touched). Arrow keys move along the strip, so the whole
// navigation is point-and-press — the user never types a file query.
export function WorkTabs({ tabs, active, marks = {}, onActivate, onClose }: Props) {
  const slots = tabSlots(tabs, active);
  if (slots.length === 0) return null;

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    onActivate(stepTab(tabs, active, event.key === "ArrowRight" ? 1 : -1));
  };

  return (
    <div
      className="work-tabs"
      role="tablist"
      aria-label="打开的文件"
      onKeyDown={onKeyDown}
    >
      {slots.map((slot) => (
        <div
          key={slot.path}
          className={slot.active ? "work-tab active" : "work-tab"}
          data-work-tab={slot.path}
          role="presentation"
        >
          <button
            role="tab"
            aria-selected={slot.active}
            aria-label={tabAriaLabel(slot)}
            className="work-tab-label"
            title={marks[slot.path]?.title ? `${slot.path}——${marks[slot.path].title}` : slot.path}
            onClick={() => onActivate(slot.path)}
          >
            {slot.label}
            {marks[slot.path]?.label ? (
              // The dot keeps the mark from reading as part of the file name.
              <span className="work-tab-mark"> · {marks[slot.path].label}</span>
            ) : null}
          </button>
          <button
            className="work-tab-close"
            aria-label={`关闭 ${slot.label} 标签`}
            title="关闭标签（文件本身不会被删除）"
            onClick={() => onClose(slot.path)}
          >
            ×
          </button>
        </div>
      ))}
    </div>
  );
}
