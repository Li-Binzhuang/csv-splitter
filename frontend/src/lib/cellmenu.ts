// The header has a menu; a cell only had shortcuts. Right-click is where a spreadsheet
// user looks first, so the four things one actually wants there live in one list.

export type CellMenuAction = "copy-value" | "copy-row" | "filter-value" | "comment" | "detail";

export interface CellMenuItem {
  id: CellMenuAction;
  label: string;
  /** Why it is unavailable, or "" when it is available. */
  disabledReason: string;
}

export interface CellMenuInput {
  /** The cell's text; empty cells cannot be filtered on. */
  value: string;
  column: string;
  /** A comment already exists on this cell. */
  hasComment?: boolean;
}

export function cellMenuItems(input: CellMenuInput): CellMenuItem[] {
  const hasValue = input.value.trim() !== "";
  const hasColumn = input.column.trim() !== "";
  const filterReason = !hasValue
    ? "这个单元格是空的，没法按它筛选"
    : hasColumn
      ? ""
      : "需要先选中一个单元格";
  return [
    { id: "copy-value", label: "复制这个值", disabledReason: hasValue ? "" : "这个单元格是空的" },
    { id: "copy-row", label: "复制整行（制表符分隔）", disabledReason: "" },
    {
      id: "filter-value",
      label: hasValue ? `只看 ${input.column} = ${clip(input.value)}` : "只看这个值",
      disabledReason: filterReason,
    },
    {
      id: "comment",
      label: input.hasComment ? "编辑这个单元格的批注" : "给这个单元格加批注",
      disabledReason: "",
    },
    { id: "detail", label: "查看整行详情", disabledReason: "" },
  ];
}

function clip(value: string): string {
  const text = value.trim();
  return text.length <= 18 ? text : `${text.slice(0, 17)}…`;
}

/** The context menu's own ids, mapped onto the shell's command ids. */
export function menuIdFor(action: CellMenuAction): string {
  switch (action) {
    case "copy-value":
      return "copy";
    case "copy-row":
      return "copy-row";
    case "filter-value":
      return "filter-value";
    case "comment":
      return "add-note";
    case "detail":
      return "inspect-cell";
  }
}

/** An empty cell gets no clause; anything else is `column=value` for the filter engine. */
export function filterClauseForValue(column: string, value: string): string | null {
  const name = column.trim();
  const text = value.trim();
  if (!name || !text) return null;
  return `${name}=${text}`;
}
