// "共 0 行" is four different situations, and a person can act on only one of them.
//
// A header-only file is fine and finished; a 0-byte file is not a table at all; a filter
// that matches nothing is the user's own doing. Telling them apart is the difference
// between "nothing to do here" and "something is wrong, check the file".

export type EmptyKind = "none" | "no-header" | "no-rows" | "filtered";

export interface EmptySheet {
  kind: EmptyKind;
  title: string;
  hint: string;
  /**
   * A search that lands on the help for this situation. An empty table is where people
   * get stuck, and the help overlay otherwise only appears for those who already know `?`.
   */
  helpQuery: string;
  /**
   * The one thing that would show data again. When it is true the caller must render a
   * single button next to this text; the help door explains the feature, it does not undo it.
   */
  clearable: boolean;
}

export interface EmptySheetInput {
  total: number;
  columnCount: number;
  hasFilter: boolean;
  /** The sheet failed to open at all (e.g. a 0-byte file has no header row). */
  sheetError?: string;
}

export function emptySheetState(input: EmptySheetInput): EmptySheet {
  if (input.sheetError) {
    return {
      kind: "no-header",
      title: "读不出表头",
      hint: "文件可能是空的，或者根本没有表头行。换一个文件，或先用「导入追加…」把数据补进来。",
      helpQuery: "导入",
      clearable: false,
    };
  }
  if (input.total > 0) {
    return { kind: "none", title: "", hint: "", helpQuery: "", clearable: false };
  }
  if (input.hasFilter) {
    return {
      kind: "filtered",
      title: "当前筛选没有匹配行",
      hint: "条件太窄了：放宽或清除筛选就能看到数据。文件本身没有变化。",
      helpQuery: "筛选",
      // The only empty state with a one-click fix: the file is fine, the condition is not.
      clearable: true,
    };
  }
  if (input.columnCount === 0) {
    return {
      kind: "no-header",
      title: "读不出表头",
      hint: "没识别到任何列。确认这是逗号分隔的表，或换个分隔符再试。",
      helpQuery: "分隔符",
      clearable: false,
    };
  }
  return {
    kind: "no-rows",
    title: "这张表只有表头，没有数据行",
    hint: "列已经读到了，只是下面没有任何一行。可以用「导入追加…」往里加数据。",
    helpQuery: "导入",
    clearable: false,
  };
}
