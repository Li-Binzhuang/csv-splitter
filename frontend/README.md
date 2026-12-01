# csvx workbench (separate frontend)

里程碑与 DoD 见 [`docs/FRONTEND_MILESTONES.md`](../docs/FRONTEND_MILESTONES.md)。

This directory is its own npm project. It builds with Vite and talks to
`csvx serve` over HTTP only — it never imports Rust code, never runs the
formula engine locally, and is not part of the cargo workspace.

```sh
cd frontend
npm install
npm run dev      # http://localhost:5173
```

Point the app at a running backend:

```sh
csvx serve --root <folder> --port 8765
# then in the UI set the "serve base" field, or:
VITE_CSVX_API=http://127.0.0.1:8765 npm run dev
```

What is wired today (M1–M39 + F9 + M-UX1):

- `GET /schema` — column names/kinds for the header;
- `GET /rows?start=&count=` — 100-row windows, deep offsets come from the
  backend's windowing (the page never materialises the whole file);
- `POST /edit?action=transaction&preview=1` then the same ops without
  `preview` — preview shows operations/affected rows/journal hash and writes
  nothing until you press apply;
- `/undo`, `/redo` (via `POST /edit?action=undo|redo`) and `GET /journal` —
  the same journal the CLI reads (`<file>.journal`);
- `where` / `order` boxes feed `/rows?where=&order=` (the backend does the
  filtering and SQL ordering, so deep offsets stay cheap); `/filter` supplies
  the matched-row count;
- `search` box calls `/search` and jumps the window to the first 1-based hit;
- report panel embeds `${base}/report?specText=&format=html` in an iframe — the
  backend's own `csvx report` HTML, never a local copy;
- gate panel calls `/gate?minRows=&maxEmpty=&unique=` and renders the backend's
  `passed` / `failures`, without recomputing any verdict;
- insights panel: `/pivot` (rows/values) as a small grid, `/chart` (x/y/type) as
  bars whose values come from the backend, and `/capabilities` (engines, route
  counts, limits) — all read-only;
- edits apply through `POST /edit?action=set&expect=<value seen>`: a cell that
  changed elsewhere makes the backend answer 409 and nothing is written; the
  table reloads and says so;
- the `key` box and row tracking use `/rows?keys=b:12`: after a delete shifts the
  sheet, the note says where the row went, and `missing` says when it is gone.
- the table is virtual: it paints visible rows + overscan only, keeps a bounded
  window cache (`src/lib/virtual.ts`), and fetches 200-row blocks from `/rows`
  on demand — 120k rows scroll without a full-table read.
- xlsx stays on the backend: `/xlsx?path=book.xlsx` returns the backend importer's
  window (columns/rows/total) and the panel links to `/download` for the original
  file — the browser never opens a workbook itself.
- export stays on the backend too: with a `where` active the toolbar links to
  `/export?where=...` (the backend writes the CSV, attachment) and `download file`
  serves the original through `/download`.
- column filters: the toolbar builds clauses per `/schema` kind (text vs number vs
  date operators) and joins them with `|` (the backend's AND, `src/lib/filters.ts`);
  chips remove one clause at a time and the matched count comes from `/rows`.
- region writes: shift-click builds a rectangle (capped at 200 cells), `preview fill`
  shows the transaction, and applying it is one `/edit?action=transaction` whose
  single undo restores every cell (`src/lib/ranges.ts`).
- keys: arrows move the cursor cell, Tab/Shift+Tab walk rows, Home/End jump columns,
  Enter stages the preview and Esc cancels (`src/lib/keys.ts`); empty sheets and
  filtered-to-nothing states say so, and a failed load offers retry.
- recently opened files are kept in localStorage (newest first, max 5, deduped by
  path: `src/lib/recent.ts`); the chips above the file picker reopen one in a click.
- frozen columns: `/sheet` (and every `/rows` window) reports `frozenColumns`; the
  table pins that leading run to the left while the rest scrolls (`src/lib/frozen.ts`).
- column profiles: `/analyze` returns rows/empty/distinct/numeric/top per column and
  `StatsPanel` formats them as cards (`src/lib/stats.ts`) — no statistics run here.
- the footer under the table labels the current view (`src/lib/summary.ts`):
  rows, columns, the filter's matched count, the order and journal edits.
- theme: system / light / dark is persisted in localStorage and painted as
  `data-theme` on the document root (`src/lib/theme.ts`); the CSS media query is
  only the fallback for the system setting.
- compare: pick a second file in the `compare` select and its own DataTable is
  mounted below the first one — separate scroll, filters and edits, one serve.
- fill matched: after a `/search`, pick a column and a value and the hits become
  one transaction (`src/lib/replace.ts`, capped at 500 rows, `;` refused); a
  single undo restores every filled cell.
- go to row: type a 1-based row number and the table scrolls there with the row
  highlighted (`src/lib/goto.ts` clamps past-the-end numbers to the last row).
- column visibility: the `columns:` chips hide/show one column at a time, the last
  one cannot be hidden, and the choice is stored per file path (`src/lib/columns.ts`).
- a `/search` highlights every hit row in amber (`src/lib/hits.ts`, first 500),
  while the most recent go-to row keeps the blue tint.
- columns size themselves from the header plus the first block's samples,
  clamped to 80–320px (`src/lib/widths.ts`); sticky frozen offsets accumulate those
  widths, not a fixed 120px.
- shift-selected rectangles can be copied as TSV (`copy`, `src/lib/tsv.ts`): header
  line plus one line per row, tabs/newlines inside values turned into spaces.
- clicking a header sorts it asc → desc → off (`src/lib/sort.ts`); the cycle writes
  `order=col:asc/desc` and the backend does the ordering.
- `top values` shows the selected column's most frequent values from `/analyze`
  (`src/lib/top.ts`, capped at 12) with the count and share of sampled rows.
  Clicking a value applies `column=value` as a filter chip (empty values use the
  `empty` operator), so the panel turns profiling into navigation.
- with a filter active the toolbar offers both `export result (CSV)` and
  `export result (xlsx)`; `format=xlsx` makes the backend workbook writer produce
  the attachment, so the browser never builds a spreadsheet.
- `validation` runs `/validate` with semicolon-separated checks (e.g.
  `name:not-empty;amount>=0`) and lists the violations the backend reports.
- the same filter exports as JSON (array of column-keyed objects) or NDJSON
  (`format=json|ndjson`), both generated by the backend.
- every panel reports failures through `describeError` (`src/lib/errors.ts`): the
  backend message plus the next step for that status (409 reload, 504 narrow the
  window, unreachable serve).
- `workbook index` scans `/book` and lists every sheet with rows/columns/size and
  journal state; clicking a name opens it in the workspace.
- the secondary panels (profiles, validation, workbook index, insights, report)
  have a `hide`/`show` toggle that persists in localStorage (`src/lib/panels.ts`).
- `api catalog` reads `/spec` and `/ops` and renders the route/limited counts and
  write operations grouped by effect — the backend contract, not a copy of it.
- `?` opens a keyboard help sheet listing the table bindings (`src/lib/shortcuts.ts`);
  Esc or a click on the backdrop closes it.
- with edits pending the table shows a journal strip: op count, undo/redo state and
  the newest descriptions straight from `/journal` (`src/lib/journal.ts`).
- `inspect cell` reads `GET /cell` for the cursor cell and shows the backend value,
  its row key and the sheet total (`src/lib/cell.ts`).
- the key box jumps by stable row key: `b:12`, `v:3` or a bare line number, and says
  so when the key is gone from the sheet (`src/lib/keyloc.ts`).
- `preview export` fetches `/export?format=json&limit=100` first and shows the header
  plus the first rows before any download (`src/lib/exportview.ts`).
- The “profiles” drawer is a column overview table: kind, empty share, sampled (or exact) distinct, top values, numeric range; “full profile (exact)” asks `/analyze` for the exact numbers (`src/lib/columnview.ts`).
- The “sheet preview” drawer shows the open sheet's first five rows plus the other sheets in the folder (from `/book` + `/rows`); it never parses a file itself.
- Every column header has a `▾` shortcut menu: 只显示空值 / 排除空值 / one sampled value — all three produce the same clauses the filter dialog builds (`src/lib/columnmenu.ts`); deep offsets past the cached prefix now page through SQL instead of failing.
- Right-click → 上方插入空行 / 下方插入空行 / 删除本行 runs one transaction with a preview first, so one undo restores the sheet.
- Right-click → 添加 / 编辑备注 keeps a browser-local note per cell (A1 address, never written to the journal); a dot marks cells that have one.
- `freeze rows` keeps the first 1/2/3/5 rows on screen while the rest scrolls (toolbar select or 视图 → 冻结行); the grid renders those rows once and starts the window after them.
- 编辑 → 粘贴（TSV） anchors multi-row clipboard text at the selected cell, previews the affected cells and applies one transaction (one undo restores all of it).
- Selecting a numeric cell shows a sampled sum/mean line in the toolbar (`/stats` sample of 5,000 rows, labelled as a sample).
- 保存视图… names the current filter+sort; the 视图 dropdown restores it by name and 删除此视图 removes it (`csvx.namedviews.v1`).
- The overview can copy its type distribution (numeric/text/date/boolean columns with names).
- The overview can copy each visible column's distinct count and share.
- The overview can copy the list of constant columns (exactly one value in the sample).
- The overview can copy each visible column's empty count and share.
- Clicking a chart bar or pie slice filters the grid to that category; clearing the filter chip restores the full sheet.
- Editing a cell offers this column's most frequent values as a datalist; typing is still allowed.
- 数据 → 跨表引用列 joins columns by key through /lookup and opens the derived CSV (#N/A marks misses).
- 数据 → 合并 / 拆分文件 merges checked CSVs or partitions the current sheet into a tar of per-value CSVs.
- 数据 → 分组汇总 supports dragging field chips into rows/columns/values drop zones; values use the aggregate dropdown.
- 数据 → 多表汇总 merges checked same-shaped CSVs and shows one backend groupby summary.
- 数据 → 导入追加 appends a header-compatible CSV into a derived file, leaving both inputs untouched.
- 数据 → 校验规则 saves per-column edit-time checks; violations warn on preview/apply, /validate stays authoritative.
- 数据 → 日期范围 filters a date-like column with two native date pickers (inclusive).
- 视图 → 数据字典 shows every column's type, empty/distinct counts and frequent values, searchable.
- The empty-result sort note sits in its own paragraph.
- The empty-result sort note carries a title.
- Sort notes are merged so only one shows at a time.
- A zero match count is called out explicitly.
- Clause-count sorting is also reported when results are empty.
- Search summaries report how many matches are highlighted.
- Empty results still report the active sort.
- Search matches are highlighted in saved-set names.
- Empty-result text also reports the saved set total.
- Empty-result text names the ignored query.
- Empty search results offer a one-click clear.
- The favourites search can be cleared in one click.
- Copy confirmations name the set and sheet.
- Success and failure notices carry ✓/⚠ icons.
- Clipboard errors can be dismissed with ×.
- Copy feedback is colored by success or failure.
- Clipboard failures persist until the next copy attempt.
- Clipboard failures explain themselves.
- Copy confirmations clear themselves after three seconds.
- The copy-clauses button's title summarizes what it copies.
- A saved set's clauses can be copied to the clipboard.
- A saved set can be duplicated under a collision-free name.
- Hovering a saved set previews its clauses.
- The dialog names the active sheet.
- Each saved set carries an all/any mode badge.
- Each saved set shows its clause count.
- Closing the favourites dialog returns focus to the grid.
- Saved sets can be ordered by clause count.
- Opening the dialog focuses the save-name field.
- Saved sets can be sorted by name in either direction.
- Ctrl/Cmd+F focuses the favourites search box.
- Saved sets can be searched by name.
- Escape closes the favourites dialog through the same confirmation.
- Closing the favourites dialog with a pending import asks first.
- The export button's title names the set count and output file.
- Export is disabled while the favourites list is empty.
- An empty import file explains the required name and clause fields.
- Cancelling an import clears the file, list and error state.
- Import rejects non-JSON files with an explicit message.
- Import previews show how many entries will be added or skipped.
- Import previews name the source file.
- Exporting filter sets reports how many were written and the filename.
- Filter-set exports use a sheet-and-date filename.
- Import preview marks duplicate names as skipped.
- Importing filter sets previews names before merging.
- Saved filter sets export to JSON and import back (same-sheet rebound).
- A saved filter set can be renamed in place.
- The favourites dialog header shows the saved-set count.
- Saving over an existing filter-set name asks before overwriting.
- Applying a filter set reports clauses, mode and the matched count.
- Deleting a saved filter set asks for confirmation.
- An empty filter-favourites list explains how to save one.
- Saving a view without a selection pre-fills an unused "视图 N" name.
- The saved-view dropdown states how many views exist.
- Re-saving an existing view name asks before overwriting.
- Selecting a saved view previews its filter and sort text.
- Deleting a named view asks for confirmation first.
- Undoing a chart click names the point that was removed.
- Saving a named view previews the cleaned name and overwrite warning.
- Chart click history has a one-click clear action.
- Resetting the row height reports the cleared height.
- Chart cards badge the number of configured reference lines.
- Releasing a row-height drag reports the saved height once.
- Releasing a width drag reports the saved width once.
- The row-number gutter widens with the total row count instead of clipping.
- Recent jump chips can be cleared with one click.
- The footer names how many top rows are frozen.
- Column-width reset reports how many columns returned to autofit.
- Esc during an edit reports that nothing was written and counts cancels.
- Chart legends number each series group and append the y:agg label.
- Copying a selection reports N rows × M columns and the session copy count.
- The footer also shows the selected range as N rows / M columns.
- Successful cell writes show a local "最近 N 次单元格写入" hint.
- Keyboard help (?) filters bindings by typing a key or action.
- The footer shows the selected cell address, value and type.
- Double-click a column edge to fit that one column to sampled content.
- Line charts draw one marker per point; the chart dialog can hide them.
- Export dialog hides download links until at least one column is picked.
- Chart cards show a per-series legend with a collapse toggle.
- Columns with a stored width show a 🔒 width-lock badge.
- 视图 → 列宽/行高复位 confirms the two size settings before clearing them.
- 恢复隐藏列 first previews every hidden column name.
- Filter dialog remembers the last operator used per column.
- Sorted column headers expose aria-sort for assistive technology.
- Dragging a column edge or row edge shows a live pixel-width badge.
- Column funnels are keyboard reachable (Tab, then Enter/Space).
- Filter chips show the row count matched by each clause.
- Chart bars/pie slices carry hover tooltips with category, value and click hint.
- 视图 → 重置全部视图 clears filters, sort, hidden columns, widths and row height after confirmation.
- Bar charts label non-zero values; the chart dialog can turn labels off.
- Comment search highlights matched runs inside each note.
- Chart board toggles gridlines and remembers the choice.
- Row jump keeps the last four visited rows as chips beside the go control.
- 批注列表 exports the visible notes as CSV with address, column, row and text.
- 视图 → 批注列表 lists every cell note, filters by text/address and jumps to the cell.
- Print preview sets header/footer, paper, orientation and rows per page; the header repeats on paper.
- Conditional-format dialog saves named rule templates and reapplies them to another column.
- 批注列表 exports CSV and Markdown with one row per note.
- 数据 → 图片列 renders http(s)/data image URLs as small thumbnails.
- 报表 preview shows the backend body line count above the iframe/markdown.
- Chart dialog accepts up to five reference-line values, drawn as red dashed lines.
- 数据 → 导出命名 sets the download filename template used by client-side exports.
- Chart cards keep a click history with undo and recent-pick chips.
- 工具栏 自适应列宽 re-measures every visible column from a sampled window.
- Click row numbers (Shift for a range) then 导出选中行 CSV writes exactly the selected rows.
- 筛选 chips → 导出筛选 CSV writes one row per clause plus the all/any mode.
- 数据 → 列说明 edits one description per column; the dictionary shows and exports them.
- 数据 → 尺寸模板 saves column widths and row height and reapplies them per sheet.
- 工具栏 复制 MD copies the current window as a Markdown table.
- 导出列 dialog offers CSV/XLSX/JSON/NDJSON with the same filter, order, column pick and row cap.
- 数据 → 筛选收藏夹 saves clause sets and reapplies them without touching sorting.
- 数据字典 exports all columns as CSV (name/type/empty/distinct/sampled/top values).
- 数据 → 列分组 creates named column groups; collapse hides only its columns, expand restores them.
- 数据 → 异常值标记 uses backend quartiles to tint cells outside 1.5×IQR.
- 数据 → 数据质量 scores columns from /analyze facts plus optional /validate duplicate checks.
- 数据 → 时间线 groups a date column via /groupby and draws one marker per date.
- 行内趋势 toggles a sparkline per visible row over the visible numeric columns.
- 数据 → 数值分布 bins one numeric column with a backend SQL GROUP BY and draws the counts.
- Report preview prints/saves as PDF through a standalone @page A4 iframe.
- Report dialog saves named templates of sections/title/format and rebuilds them with one click.
- 视图 → 工作区快照 saves/restores named view states (widths, freeze, filters, charts) per sheet.
- 视图 → 冻结列 chooses how many leading columns stay pinned; the choice is remembered per sheet and 不冻结 clears it.
- 数据 → 数据清洗 opens split/dedupe dialogs; split edits the sheet, dedupe writes a derived CSV and opens it.
- Ctrl+H opens the find/replace dialog; the backend previews matches and writes one undoable batch.
- Workbook (.xlsx) files show a sheet tab bar; switching tabs fetches that sheet's own /xlsx window and caches it. Add/rename/delete buttons edit a derived `*.csvx-edit.xlsx` copy, never the original.
- The chart board above the grid inserts bar/line/pie cards from that week's region columns; titles and axis titles are editable and stored per sheet.
- The overview can export its visible table as a CSV file (name/kind/counts/ratios).
- A 有重复值 chip keeps columns where the sample has fewer distinct values than rows.
- A 常量列 chip keeps columns whose sample has exactly one distinct value.
- The overview can copy the visible column names in their current order.
- A 几乎为空 chip keeps columns whose sample is at least half empty.
- The overview shows a unique % column and sorts by that ratio.
- The overview can copy the list of columns holding more than one distinct value.
- The overview can copy the list of columns with empties and their counts.
- The overview shows an empty % column and sorts by that ratio, not just the raw count.
- The overview also has a 高唯一 chip; the two cardinality chips are mutually exclusive.
- The overview has a 低唯一 chip (distinct ≤ 10), stackable with the other chips.
- The overview's 恢复默认顺序 button clears its sort, chips and search in one click.
- A column's menu can 固定此列宽 (persisted per sheet) or 恢复自动宽度; dragging the header edge still works.
- When a type was marked, the menu shows a single 恢复推断类型 action at the top.
- A column's menu can mark a column as text or number (badge only; undo via 恢复推断), remembered per sheet.
- A column's menu can copy its inferred data type (column, badge and what the type can do).
- A column's menu can copy its ten most frequent values (the backend groups and orders by count).
- A column's menu can copy its distinct values with counts (backend group-by, capped at 100 groups).
- A column's menu can preview its first 100 rows (read-only, one column, copyable as two TSV columns).
- A column's menu can hide or show its data bars; the choice is remembered per sheet.
- The overview shows and copies its scale (sheet rows / sampled rows / exact or sampled).
- The overview can copy the list of columns with no empties in the sample.
- The overview can copy a column's empty count and sample share (column, count, percent).
- The column overview can copy a column's sampled top values as two TSV columns (value and count), ready to paste back.
- A column's menu can clear only that column's filter conditions while keeping the other chips.
- A column's menu can show only duplicate values (backend counts > 1, top eight become an OR filter).
- A column's menu can sort it ascending or descending directly, without cycling the header.
- A column's menu can copy its empty rate (counts and share).
- A column's menu can copy its unique-value count with the sampled row count.
- A column's menu can copy its name or the filter clauses that apply to it (disabled when the column has no filter).
- Each filter chip has 只留此条 when several are active: one click drops the other conditions and keeps exactly that clause.
- The AND/OR choice is remembered per sheet (`csvx.filtermode.v1`), so reopening a file restores the mode you used.
- A column's quick menu can copy its presentation style to all numeric columns or all text columns (dates are neither); nothing is written to the sheet.
- A 全部满足 / 任一满足 dropdown chooses between `where` and `whereAny`; with one clause the hint says the two are identical.
- Group & summarize results export from the dialog: 下载汇总 CSV / 复制汇总 (only the rows the backend returned; no aggregation in the browser).
- After a successful evaluation, 应用到整列… opens the formula-column dialog seeded with that expression; the backend computes the whole column and undo removes it.
- The formula bar evaluates `=` expressions through the backend (`/formula`): A1 ranges like `=SUM(B2:B10)`, whole-column `=SUM(amount)`, and column-name expressions; the result lands as a preview and a bad formula shows a readable error without writing anything.
- The formula bar keeps the last five successful formulas per sheet (最近公式 dropdown); the list is browser-local and only formulas starting with `=` are kept.
- Landing: on load the app opens the remembered sheet, else big.csv, else the first csv/tsv; while `/files` is pending a skeleton grid fills the main area and an empty folder says so instead of spinning forever.
- The toolbar 历史 dropdown keeps the last five filter+sort combinations per sheet; picking one restores it (no typing).
- 导出列… also picks a row cap (1,000 / 10,000 / 100,000) and warns when the current filter exceeds it.
- 导出列… lets you tick the columns that leave the app; the link adds `columns=` and refuses unknown names (400).
- The export links carry the filter and order on screen (caption via 中文 clause names), and the backend applies the same order to CSV/xlsx/JSON/NDJSON.
- Ctrl+Shift+F / V / R / C jump straight to find-all, paste, frozen rows and focus-column; the help sheet lists them.
- Clicking a row number opens a narrow row drawer: every visible column as 列名 → 值, any notes on that row, and a copy-the-row button.
- Drag a column header onto another to reorder it (remembered per sheet; 视图 → 列顺序复位 returns the sheet's own order). All features still address columns by name.
- Each header carries a tiny type badge (数/日/文/是) from `/schema`, with a tooltip explaining what that type enables.
- The column menu shows the sampled facts for that column (empties, unique count, numeric sum/mean) and hints when a column is unique-per-row or a good grouping key.
- 列头菜单 → 设置列别名… shows a business name on the header only; filters, sorts and exports keep the real column name.
- 列头菜单 → 只看这一列 hides every other column (presentation only); the dashed chip in the columns strip brings them back.
- Active filters render as Chinese chips (city 等于 Puebla / amount 不小于 500); clicking × removes just that clause and re-queries.
- 查找全部 lists the matched rows from the current search in a small panel; clicking a row jumps to it, and a truncated search says "≥" instead of claiming a total.
- The overview has 有空值 / 数值列 chips that stack with the name search, plus a status line naming the active filters.
- Column overview headers sort by name/empty/distinct; click again to reverse (▲/▼ shows the direction).
- The column overview rows carry 筛空值 / 升序 buttons that drive the same filter and sort paths as the header menu.
- The column header menu styles a column (left/center/right, bold, palette colour); styles are display-only, kept per sheet, and never change cells (`src/lib/columnstyle.ts`).
- Drag the row-number header's bottom edge to change row height (18–80px); double-click, or 视图 → 行高复位, returns to the density default (`src/lib/rowheight.ts`).
- Drag a header's right edge to resize a column; double-click it (or 视图 → 列宽复位) to return to autofit widths (`src/lib/resize.ts`).
- 视图 → 打印预览… prints the window on screen through the browser; `@media print` drops the chrome and unsticks the header so the sheet alone reaches paper (`src/lib/printview.ts`).
- Reopening a sheet restores its last filter and sort from `csvx.view.v1`; a shared-link hash takes priority over the saved view.
- 视图 → 复制视图链接 puts `path/where/order` in the URL hash; opening that link restores the same sheet and filter (`src/lib/shareview.ts`).
- The header row and row-number gutter are sticky on both axes, so scrolling never hides which column or row you are on.
- 文件 → 转换… exports the whole sheet or the current filter as csv/xlsx/json/ndjson from one form (`src/lib/convert.ts`); `/export` needs no expression for the whole-file case.
- `bars on` draws a proportional bar behind numeric cells (sampled min–max per column); 格式 → 数据条开关 toggles it (`src/lib/databar.ts`).
- 编辑 → 锁定 / 解锁编辑 (or the toolbar 🔒) makes every edit entry point refuse with a hint; nothing is written to the backend.
- 格式 → 数字格式… applies per-column thousands / fixed decimals / percent display; the stored text never changes (`src/lib/numberformat.ts`).
- 格式 → 条件格式… adds rules (column + comparison + value + colour) that paint matching cells; the stored values never change and rules are remembered per sheet.
- A filtered window that exceeds the cache prefix reports a lower bound; the grid asks `/filter` for the real `matched` count and shows it exactly when the sheet is pristine (`src/lib/total.ts`).
- No expression syntax is exposed anywhere: grouping uses 数据 → 分组汇总 (dialog), validation rules are built from column/rule dropdowns (raw text only inside a closed "advanced" fold), and the row box accepts `42` or `A42` (plus 数据 → 跳转到行…). Internal row keys never reach the UI.
- `autofit on` widens a column to the text currently on screen (it never shrinks, so the grid stays put); 视图 → 列宽自适应开关 toggles it (`src/lib/autofit.ts`).
- `find` highlights every hit and `◀ hit` / `hit ▶` step through them with a `k / N` counter (`src/lib/searchnav.ts`).
- 视图 → 预热列式缓存 starts `POST /parquet` and polls `GET /job`; after it finishes, sorted/filtered deep offsets on a 5M-row sheet drop from ~0.9s to 17–28ms.
- 数据 → 插入函数列 opens a wizard (12 formula shapes, column/number slots, live preview); the backend evaluates the new column per row and one undo removes it (`src/lib/formulawizard.ts`).
- 数据 → 生成报表 opens a checkbox builder (8 sections, title, md/html) and renders the backend's report in an iframe; the `specText` it sends is never typed by hand (`src/lib/reportspec.ts`).
- 数据 → 数据校验… opens a rule form (column + rule dropdown + optional value); 发布门禁… opens minRows / maxEmpty / unique-columns and shows pass/fail (`src/lib/validateform.ts`).
- the top bar is 文件/编辑/视图/数据/格式 (`src/lib/menus.ts`): every entry runs an
  action or opens a dialog; right-clicking a cell offers edit / filter-by-value /
  sort asc/desc / copy / inspect. No menu asks for a typed expression.
- `group…` opens a field-list pivot builder: pick row fields, an optional column
  axis, and value fields with an aggregate dropdown; a plain group-by hits
  `/groupby`, a cross-tab hits `/pivot` (`src/lib/pivotbuild.ts`).
- header badges and a `types:` bar come from `/schema`'s `kind`; clicking a kind
  hides/shows every column of that kind (`src/lib/kinds.ts`).
- **grid-first shell (M-UX1)**: the table owns the viewport; opening the app loads a
  file immediately (`big.csv` first, else the remembered file, else any csv/tsv).
  A formula bar shows the selected cell's A1 address and text and submits edits
  through preview → apply; sheet tabs come from `/book`; profiles, insights, report,
  validation, xlsx and the API catalog live in a side drawer (`src/App.tsx`,
  `src/lib/grid.ts`, `src/lib/startup.ts`).
- `compact rows` switches between 24px and 18px rows; the virtual window follows the
  new height and the choice is remembered (`src/lib/density.ts`).
- each column chip has a 📌 pin: clicking pins the leading run up to that column (or
  unpins from it), starting from `/sheet`'s `frozenColumns`.

Frontend-side rule: rows, edits, undo and redo are always the backend's
答案; this page only renders them.

## Tests

```sh
npm run build            # tsc -b + vite build
../scripts/frontend_smoke.sh   # starts csvx serve, runs the API contract tests
```

`scripts/frontend_smoke.sh` also verifies the CLI sees an HTTP-applied cell, so
"frontend undo/redo agrees with CLI" is covered by one shared journal file.

## Release a build

```sh
cd frontend
npm run release                 # build + scripts/check_dist.mjs
../scripts/frontend_release_smoke.sh   # static-serve the dist and fetch index + asset
```

`npm run release` fails if the entry loses its `#root`, references a missing or
empty asset, or the bundle mentions a telemetry endpoint (the product promise is
loopback-only). Hosting is deliberately boring: the bundle is static, so serve
`frontend/dist` with any file server and point it at `csvx serve` via the
"serve base" field. The backend keeps CORS on and stays on loopback.
