// The menu bar's model. Every entry is a button or a dialog — there is no text
// command anywhere in these menus. Menus are sectioned so no dropdown becomes a
// wall of rows: one section never holds more than SECTION_LIMIT entries.

export type MenuId = "file" | "edit" | "view" | "data" | "insert" | "format" | "help";

export interface MenuItem {
  id: string;
  label: string;
  /** Dialog entries open a visual builder; actions run directly. */
  kind: "action" | "dialog";
  hint?: string;
  /** Items with the same section render under one header. */
  section?: string;
  /** Words the command palette should also match, when the label alone would lose them. */
  keywords?: string[];
  /**
   * A menu row that is showing but cannot run right now. Disabled rows stay in
   * the menu on purpose — hiding them makes the menu a different shape every
   * time — so the reason has to travel with them: `disabledReason` is what the
   * row says out loud (title, and the accessible name) when it is inert.
   */
  disabled?: boolean;
  disabledReason?: string;
}

export interface MenuGroup {
  id: MenuId;
  label: string;
  items: MenuItem[];
}

/** The quick-access bar above the formula bar: five tools, no typing. */
export interface QuickTool {
  id: string;
  label: string;
  title: string;
}

export const QUICK_TOOLS: QuickTool[] = [
  { id: "undo", label: "撤销", title: "撤销上一次编辑（与命令行共用同一份记录）" },
  { id: "redo", label: "重做", title: "重做上一次撤销" },
  { id: "filter", label: "筛选", title: "打开筛选条件构建器" },
  { id: "sort", label: "排序", title: "打开排序构建器" },
  { id: "export", label: "导出", title: "导出 CSV / xlsx / JSON / NDJSON 或预览导出" },
];

/** The seven drawers the view menu can slide in from the right. */
export interface PanelEntry {
  id: string;
  label: string;
}

export const PANELS: PanelEntry[] = [
  { id: "stats", label: "统计面板" },
  { id: "insights", label: "洞察面板" },
  { id: "preview", label: "工作表预览" },
  { id: "report", label: "报表面板" },
  { id: "validate", label: "校验面板" },
  { id: "xlsx", label: "xlsx 工作簿" },
  { id: "catalog", label: "API 目录" },
];

export const SECTION_LIMIT = 8;

export const MENUS: MenuGroup[] = [
  {
    id: "file",
    label: "文件",
    items: [
      { id: "open", label: "打开表格…", kind: "dialog", section: "打开" },
      { id: "footprint", label: "这个目录里有什么…", kind: "dialog", section: "目录", hint: "csvx 在这里留下了哪些文件、哪些可以删（只列清单，不删）" },
      { id: "export-csv", label: "导出 CSV", kind: "action", section: "导出" },
      { id: "export-xlsx", label: "导出 xlsx", kind: "action", section: "导出" },
      { id: "export-json", label: "导出 JSON", kind: "action", section: "导出" },
      { id: "export-ndjson", label: "导出 NDJSON", kind: "action", section: "导出" },
      { id: "export-preview", label: "导出预览…", kind: "dialog", section: "导出" },
      { id: "export-parts", label: "分卷导出…", kind: "dialog", section: "导出" },
      { id: "export-columns", label: "导出列…", kind: "dialog", section: "导出" },
      { id: "convert", label: "格式转换…", kind: "dialog", section: "文件操作" },
      { id: "merge-split", label: "合并 / 拆分文件…", kind: "dialog", section: "文件操作" },
      { id: "lookup", label: "跨表引用列…", kind: "dialog", section: "文件操作" },
      { id: "import-csv", label: "导入追加…", kind: "dialog", section: "文件操作" },
      { id: "export-bundle", label: "导出视图 ZIP…", kind: "dialog", section: "导出包" },
      { id: "exportname", label: "导出命名…", kind: "dialog", section: "导出包" },
    ],
  },
  {
    id: "edit",
    label: "编辑",
    items: [
      { id: "undo", label: "撤销", kind: "action", section: "撤销与重做", hint: "↑ 与 CLI 共享 journal" },
      { id: "history", label: "编辑历史…", kind: "dialog", section: "撤销与重做", hint: "看改了什么；可退回到某一条之前" },

      { id: "redo", label: "重做", kind: "action", section: "撤销与重做" },
      { id: "edit-cell", label: "编辑选中格…", kind: "dialog", section: "单元格" },
      { id: "inspect-cell", label: "单元格详情…", kind: "dialog", section: "单元格" },
      { id: "copy", label: "复制选中区域（TSV）", kind: "action", section: "单元格" },
      { id: "paste", label: "粘贴（TSV，一次事务）…", kind: "dialog", section: "单元格" },
      { id: "search", label: "查找…", kind: "dialog", section: "查找与替换" },
      { id: "replace", label: "查找替换…", kind: "dialog", section: "查找与替换", hint: "Ctrl+H" },
      { id: "add-note", label: "添加 / 编辑备注…", kind: "dialog", section: "备注与批注" },
      { id: "comments", label: "批注列表…", kind: "dialog", section: "备注与批注" },
      { id: "lock-toggle", label: "锁定 / 解锁编辑", kind: "action", section: "编辑保护" },
    ],
  },
  {
    id: "view",
    label: "视图",
    items: [
      { id: "density", label: "紧凑 / 舒适行高", kind: "action", section: "行与列" },
      { id: "style-preset", label: "表格样式…", kind: "dialog", section: "行与列" },
      { id: "autofit", label: "列宽自适应开关", kind: "action", section: "行与列" },
      { id: "autofit-all", label: "全部列自适应", kind: "action", section: "行与列" },
      { id: "reset-widths", label: "列宽复位（自适应）", kind: "action", section: "行与列" },
      { id: "freeze-rows", label: "冻结行（循环 1/2/3/5）", kind: "action", section: "冻结" },
      { id: "freeze-pane", label: "冻结窗格…", kind: "dialog", section: "冻结" },
      { id: "pin", label: "冻结列…", kind: "dialog", section: "冻结" },
      { id: "reset-view", label: "重置全部视图…", kind: "dialog", section: "重置视图" },
      { id: "reset-size", label: "列宽/行高复位…", kind: "dialog", section: "重置视图" },
      { id: "reset-row-height", label: "行高复位（随密度）", kind: "action", section: "重置视图" },
      { id: "reset-column-order", label: "列顺序复位（按原始顺序）", kind: "action", section: "重置视图" },
      { id: "tools", label: "表格工具抽屉", kind: "action", section: "表格工具" },
      { id: "prewarm", label: "预热列式缓存（排序提速）", kind: "action", section: "表格工具" },
      { id: "go-to", label: "跳转到行…", kind: "dialog", section: "导航" },
      { id: "name-manager", label: "单元格名称…", kind: "dialog", section: "导航" },
      { id: "row-first", label: "跳到首行", kind: "action", section: "导航" },
      { id: "row-last", label: "跳到末行", kind: "action", section: "导航" },
      { id: "clear-activity", label: "清空操作记录", kind: "action", section: "分享与打印" },
      { id: "share-view", label: "复制视图链接", kind: "action", section: "分享与打印" },
      { id: "print", label: "打印预览…", kind: "dialog", section: "分享与打印" },
      { id: "page-setup", label: "分页预览…", kind: "dialog", section: "分享与打印" },
      {
        id: "panel:stats",
        label: "统计面板",
        kind: "dialog",
        section: "面板（右侧抽屉）",
        // 工具栏那个按钮叫「体检」；用同一个词也要能搜到，否则从按钮知道的名词在面板里查不到。
        keywords: ["体检", "健康", "问题", "空值", "重复", "列数不齐"],
      },
      { id: "panel:insights", label: "洞察面板", kind: "dialog", section: "面板（右侧抽屉）" },
      { id: "panel:preview", label: "工作表预览", kind: "dialog", section: "面板（右侧抽屉）" },
      { id: "panel:report", label: "报表面板", kind: "dialog", section: "面板（右侧抽屉）" },
      { id: "panel:validate", label: "校验面板", kind: "dialog", section: "面板（右侧抽屉）" },
      { id: "panel:xlsx", label: "xlsx 工作簿", kind: "dialog", section: "面板（右侧抽屉）" },
      { id: "panel:catalog", label: "API 目录", kind: "dialog", section: "面板（右侧抽屉）" },
    ],
  },
  {
    id: "data",
    label: "数据",
    items: [
      { id: "filter", label: "筛选条件…", kind: "dialog", section: "筛选与排序" },
      { id: "sort", label: "排序…", kind: "dialog", section: "筛选与排序" },
      { id: "filterfav", label: "筛选收藏夹…", kind: "dialog", section: "筛选与排序" },
      { id: "range-filter", label: "数值区间筛选…", kind: "dialog", section: "筛选与排序" },
      { id: "snapshot-compare", label: "快照对比…", kind: "dialog", section: "对比" },
      // The pivot dialog was reachable only from a toolbar button labelled "group…", which
      // lives inside the tools drawer: an English word, two levels deep, for a whole feature.
      // 分组汇总… used to be a second menu item opening this same dialog, so the menu showed
      // two names for one thing. The old name lives on as a search keyword.
      {
        id: "pivot",
        label: "透视表…",
        kind: "dialog",
        section: "汇总与分析",
        keywords: ["分组汇总", "分组", "group"],
      },
      { id: "multisum", label: "多表汇总…", kind: "dialog", section: "汇总与分析" },
      { id: "insert-formula", label: "插入函数列…", kind: "dialog", section: "汇总与分析" },
      { id: "stats", label: "列概况", kind: "dialog", section: "汇总与分析" },
      { id: "clean", label: "数据清洗…", kind: "dialog", section: "清洗与结构" },
      { id: "colgroups", label: "列分组…", kind: "dialog", section: "清洗与结构" },
      { id: "colnotes", label: "列说明…", kind: "dialog", section: "清洗与结构" },
      { id: "workspace", label: "工作区快照…", kind: "dialog", section: "工作区" },
      { id: "sizetemplates", label: "尺寸模板…", kind: "dialog", section: "工作区" },
      { id: "validate-form", label: "数据校验…", kind: "dialog", section: "质量" },
      { id: "cellrules", label: "校验规则…", kind: "dialog", section: "质量" },
      { id: "quality", label: "数据质量…", kind: "dialog", section: "质量" },
      { id: "outliers", label: "异常值标记…", kind: "dialog", section: "质量" },
      { id: "histogram", label: "数值分布…", kind: "dialog", section: "分析视图" },
      { id: "timeline", label: "时间线…", kind: "dialog", section: "分析视图" },
      { id: "dictionary", label: "数据字典…", kind: "dialog", section: "分析视图" },
      { id: "gate", label: "发布门禁…", kind: "dialog", section: "报表与门禁" },
      { id: "report", label: "生成报表", kind: "dialog", section: "报表与门禁" },
    ],
  },
  {
    id: "insert",
    label: "插入",
    items: [
      { id: "add-note", label: "备注…", kind: "dialog", section: "备注与批注" },
      { id: "comments", label: "批注列表…", kind: "dialog", section: "备注与批注" },
      { id: "imagecolumn", label: "图片列…", kind: "dialog", section: "图片与链接" },
      { id: "links", label: "链接列…", kind: "dialog", section: "图片与链接" },
      { id: "insert-row-above", label: "上方插入空行", kind: "action", section: "行操作" },
      { id: "insert-row-below", label: "下方插入空行", kind: "action", section: "行操作" },
      { id: "delete-row", label: "删除本行", kind: "action", section: "行操作" },
      { id: "panel:preview", label: "工作表预览", kind: "dialog", section: "工作表" },
      { id: "panel:xlsx", label: "xlsx 工作簿", kind: "dialog", section: "工作表" },
    ],
  },
  {
    id: "format",
    label: "格式",
    items: [
      { id: "format", label: "条件格式…", kind: "dialog", section: "条件格式" },
      { id: "rule-manager", label: "条件格式管理器…", kind: "dialog", section: "条件格式" },
      { id: "databars", label: "数据条开关", kind: "action", section: "条件格式" },
      { id: "number-format", label: "数字格式…", kind: "dialog", section: "数字与日期" },
      { id: "daterange", label: "日期范围…", kind: "dialog", section: "数字与日期" },
      { id: "exportname", label: "导出命名…", kind: "dialog", section: "列与表" },
      { id: "sizetemplates", label: "尺寸模板…", kind: "dialog", section: "列与表" },
      { id: "colnotes", label: "列说明…", kind: "dialog", section: "列与表" },
      { id: "comments", label: "批注列表…", kind: "dialog", section: "备注" },
    ],
  },
  {
    id: "help",
    label: "帮助",
    items: [
      { id: "palette", label: "搜索命令…", kind: "dialog", section: "帮助" },
      { id: "help", label: "快捷键与用法…", kind: "dialog", section: "帮助" },
      { id: "panel:catalog", label: "API 契约", kind: "dialog", section: "开发者" },
    ],
  },
];

export function menuById(id: string): MenuGroup | null {
  return MENUS.find((menu) => menu.id === id) ?? null;
}

/** Items of one menu, or [] when the id is unknown. */
export function itemsFor(id: string): MenuItem[] {
  return menuById(id)?.items ?? [];
}

/** Consecutive items that share a section, in menu order. */
export function sectionsFor(id: string): { section: string; items: MenuItem[] }[] {
  const groups: { section: string; items: MenuItem[] }[] = [];
  for (const item of itemsFor(id)) {
    const section = item.section ?? "";
    const last = groups.at(-1);
    if (last && last.section === section) last.items.push(item);
    else groups.push({ section, items: [item] });
  }
  return groups;
}

/** Largest section in the whole model — the ≤8 rule, checked by tests. */
export function largestSection(): number {
  let largest = 0;
  for (const menu of MENUS) {
    for (const group of sectionsFor(menu.id)) largest = Math.max(largest, group.items.length);
  }
  return largest;
}

/** Context menu on a cell: the actions a user reaches for without the toolbar. */
export const CELL_MENU: MenuItem[] = [
  { id: "edit-cell", label: "编辑单元格", kind: "dialog" },
  { id: "filter-value", label: "按此值筛选", kind: "action" },
  { id: "sort-asc", label: "升序排序", kind: "action" },
  { id: "sort-desc", label: "降序排序", kind: "action" },
  { id: "copy", label: "复制选中区域", kind: "action" },
  { id: "copy-row", label: "复制整行（制表符分隔）", kind: "action" },
  { id: "inspect-cell", label: "单元格详情", kind: "dialog" },
  { id: "add-note", label: "添加 / 编辑备注", kind: "dialog" },
  { id: "insert-row-above", label: "上方插入空行", kind: "action" },
  { id: "insert-row-below", label: "下方插入空行", kind: "action" },
  { id: "delete-row", label: "删除本行", kind: "action" },
];
