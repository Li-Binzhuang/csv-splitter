// The menu bar's model. Every entry is a button or a dialog — there is no text
// command anywhere in these menus.

export interface MenuItem {
  id: string;
  label: string;
  /** Dialog entries open a visual builder; actions run directly. */
  kind: "action" | "dialog";
  hint?: string;
}

export interface MenuGroup {
  id: "file" | "edit" | "view" | "data" | "format";
  label: string;
  items: MenuItem[];
}

export const MENUS: MenuGroup[] = [
  {
    id: "file",
    label: "文件",
    items: [
      { id: "open", label: "打开表格", kind: "dialog" },
      { id: "export-csv", label: "导出 CSV", kind: "action" },
      { id: "export-xlsx", label: "导出 xlsx", kind: "action" },
      { id: "export-json", label: "导出 JSON", kind: "action" },
      { id: "export-ndjson", label: "导出 NDJSON", kind: "action" },
      { id: "convert", label: "转换…", kind: "dialog" },
    ],
  },
  {
    id: "edit",
    label: "编辑",
    items: [
      { id: "undo", label: "撤销", kind: "action", hint: "↑ 与 CLI 共享 journal" },
      { id: "redo", label: "重做", kind: "action" },
      { id: "edit-cell", label: "编辑选中格", kind: "dialog" },
      { id: "inspect-cell", label: "单元格详情", kind: "dialog" },
  { id: "add-note", label: "添加 / 编辑备注", kind: "dialog" },
      { id: "replace", label: "查找替换…", kind: "dialog", hint: "Ctrl+H" },
      { id: "copy", label: "复制选中区域（TSV）", kind: "action" },
      { id: "paste", label: "粘贴（TSV，一次事务）", kind: "dialog" },
      { id: "lock-toggle", label: "锁定 / 解锁编辑", kind: "action" },
    ],
  },
  {
    id: "view",
    label: "视图",
    items: [
      { id: "density", label: "紧凑 / 舒适行高", kind: "action" },
      { id: "autofit", label: "列宽自适应开关", kind: "action" },
      { id: "filter", label: "筛选条件…", kind: "dialog" },
      { id: "sort", label: "排序…", kind: "dialog" },
      { id: "share-view", label: "复制视图链接", kind: "action" },
      { id: "print", label: "打印预览…", kind: "dialog" },
      { id: "freeze-rows", label: "冻结行（循环 1/2/3/5）", kind: "action" },
      { id: "reset-widths", label: "列宽复位（自适应）", kind: "action" },
      { id: "reset-size", label: "列宽/行高复位…", kind: "dialog" },
      { id: "reset-view", label: "重置全部视图…", kind: "dialog" },
      { id: "reset-row-height", label: "行高复位（随密度）", kind: "action" },
      { id: "reset-column-order", label: "列顺序复位（按原始顺序）", kind: "action" },
      { id: "prewarm", label: "预热列式缓存（排序提速）", kind: "action" },
      { id: "theme", label: "主题切换", kind: "action" },
    ],
  },
  {
    id: "data",
    label: "数据",
    items: [
      { id: "group", label: "分组汇总…", kind: "dialog" },
      { id: "insert-formula", label: "插入函数列…", kind: "dialog" },
      { id: "go-to", label: "跳转到行…", kind: "dialog" },
      { id: "stats", label: "列概况", kind: "dialog" },
      { id: "clean", label: "数据清洗…", kind: "dialog" },
      { id: "merge-split", label: "合并 / 拆分文件…", kind: "dialog" },
      { id: "lookup", label: "跨表引用列…", kind: "dialog" },
      { id: "validate-form", label: "数据校验…", kind: "dialog" },
      { id: "cellrules", label: "校验规则…", kind: "dialog" },
      { id: "import-csv", label: "导入追加…", kind: "dialog" },
      { id: "multisum", label: "多表汇总…", kind: "dialog" },
      { id: "export-bundle", label: "导出视图 ZIP…", kind: "dialog" },
      { id: "links", label: "链接列…", kind: "dialog" },
      { id: "histogram", label: "数值分布…", kind: "dialog" },
      { id: "timeline", label: "时间线…", kind: "dialog" },
      { id: "quality", label: "数据质量…", kind: "dialog" },
      { id: "outliers", label: "异常值标记…", kind: "dialog" },
      { id: "colgroups", label: "列分组…", kind: "dialog" },
      { id: "filterfav", label: "筛选收藏夹…", kind: "dialog" },
      { id: "sizetemplates", label: "尺寸模板…", kind: "dialog" },
      { id: "colnotes", label: "列说明…", kind: "dialog" },
      { id: "gate", label: "发布门禁…", kind: "dialog" },
      { id: "report", label: "生成报表", kind: "dialog" },
      { id: "search", label: "查找", kind: "dialog" },
    ],
  },
  {
    id: "format",
    label: "格式",
    items: [
      { id: "pin", label: "冻结列", kind: "dialog" },
      { id: "workspace", label: "工作区快照…", kind: "dialog" },
      { id: "comments", label: "批注列表…", kind: "dialog" },
      { id: "dictionary", label: "数据字典…", kind: "dialog" },
      { id: "daterange", label: "日期范围…", kind: "dialog" },
      { id: "format", label: "条件格式…", kind: "dialog" },
      { id: "number-format", label: "数字格式…", kind: "dialog" },
      { id: "databars", label: "数据条开关", kind: "action" },
      { id: "export-preview", label: "导出预览", kind: "dialog" },
      { id: "xlsx", label: "xlsx 页面设置 / 工作簿", kind: "dialog" },
      { id: "api", label: "API 契约", kind: "dialog" },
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

/** Context menu on a cell: the actions a user reaches for without the toolbar. */
export const CELL_MENU: MenuItem[] = [
  { id: "edit-cell", label: "编辑单元格", kind: "dialog" },
  { id: "filter-value", label: "按此值筛选", kind: "action" },
  { id: "sort-asc", label: "升序排序", kind: "action" },
  { id: "sort-desc", label: "降序排序", kind: "action" },
  { id: "copy", label: "复制选中区域", kind: "action" },
  { id: "inspect-cell", label: "单元格详情", kind: "dialog" },
  { id: "add-note", label: "添加 / 编辑备注", kind: "dialog" },
  { id: "insert-row-above", label: "上方插入空行", kind: "action" },
  { id: "insert-row-below", label: "下方插入空行", kind: "action" },
  { id: "delete-row", label: "删除本行", kind: "action" },
];
