# xlsx 互操作 / Excel interop

状态：**导出与只读导入均已实现**。用户已解除 xlsx 禁用；仍然不做前端。

## 导出

```bash
csvx convert orders.csv --format xlsx -o orders.xlsx
```

- 流式读取 CSV，边读边写 `xl/worksheets/sheet1.xml`，不把整表放进内存；
- 首行加粗、冻结首行；
- 数字写成数值单元格；`true/false` 写成布尔；其余为 inline string；
- 前导零（如 `007`）保持文本，不被 Excel 吃掉；
- 超过 Excel 单表上限 **1,048,576 数据行**直接报错，不静默截断；
- sheet 名取文件名并清洗非法字符；
- ZIP/OOXML 由项目自己写；没有新增 xlsx 依赖。

多 sheet（一个目录 → 一个工作簿）：

```bash
csvx convert parts/ --format xlsx -o book.xlsx
```

每个 `.csv` 一张 sheet，sheet 名取文件名；目录内输出文件会被排除；sheet 名冲突
自动加后缀；每张 sheet 都有冻结首行和列宽。

MCP：

```json
{"name":"csvx_convert","arguments":{"path":"orders.csv","format":"xlsx","out":"orders.xlsx"}}
```

## 已验证

- core 单测：ZIP 成员、XML 头、inline string、数值、前导零、多 sheet；
- CLI 单测：真实 `convert` 输出可由 ZIP 读取；
- 用 openpyxl 读取导出的文件，得到：

```text
('id', 'amount', 'flag', 'note')
(1, 12.5, True, 'a&b')
(2, '007', False, '<x>')
freeze A2
```

## 只读导入

```bash
csvx convert input.xlsx --format csv -o out.csv
csvx convert input.xlsx --format csv --sheet Data -o data.csv
```

- 读取缓存值，不重算公式；
- 默认第一个 sheet；`--sheet` 按名称选择，找不到时退出 1；
- 支持 sharedStrings、inlineStr、布尔、数值、缓存公式值；
- 换行/引号字段通过 CSV 引号规则保留；
- 样式、合并单元格、图表、批注忽略；
- 内置日期/时间格式（numFmtId 14–22、45–47）按样式还原：14–17/45–47 日期，18–21 仅时间，22 日期+时间；非日期数值不猜。

MCP：

```json
{"name":"csvx_convert","arguments":{"path":"input.xlsx","format":"csv","out":"out.csv","sheet":"Data"}}
```

## 条件格式

```bash
csvx convert data.csv --format xlsx -o data.xlsx \
  --highlight "amount>1000:red;status=bad:amber" \
  --no-freeze --no-auto-filter \
  --data-validation "status:good,ok,bad" \
  --data-validation-prompt "status:Status|Choose one" \
  --data-validation-error "status:Bad status|Pick good or ok" \
  --data-validation-blank \
  --protect-sheet \
  --col-width "amount:20" \
  --protect-sheet-password test \
  --protect-sheet-allow-objects \
  --data-validation-formula "amount:AND(B2>0,B2<100)" \
  --data-validation-whole "amount:0,1200" \
  --data-validation-decimal "id:0.5," \
  --data-validation-error-style "status:warning" \
  --number-format-raw "amount:[Blue]#,##0.00" \
  --data-validation-range "status:$A$2:$A$10" \
  --data-validation-date "day:2024-01-01,2024-12-31" \
  --data-validation-time "hour:09:00,17:00" \
  --validations \
  --checks \
  --formulas \
  --conditional-formats \
  --sheet-view \
  --highlight-text \
  --headers \
  --merged \
  --widths \
  --heights \
  --visibility \
  --properties \
  --page-setup \
  --print-area "A1:B2" \
  --header-footer \
  --outline \
  --tabs \
  --comments \
  --links \
  --names \
  --dimension \
  --charts \
  --hidden \
  --theme \
  --styles A1,B2 \
  --font-color A1=FF0000 \
  --rename-sheet data=report \
  --border A1=thin:FF0000 \
  --image logo.png=A1 \
  --table Sales --table-range A1:B2 \
  --unmerge A1:B1 \
  --copy-sheet data=copy \
  --delete-sheet copy \
  --check-rule "A1:A2=A1>0:FF0000" \
  --check-icon "A2:A3=3TrafficLights1" \
  --check-top "A2:A4=3:FF0000" \
  --check-duplicate "A2:A4=00AA00" \
  --check-above "A2:A4=AB12CD" \
  --check-text "A2:A3=urgent:FFAA00" \
  --check-text-edge "A2:A3=begins:urg:1122AA" \
  --clear-checks A1:A2 \
  --align A1,B2 \
  --borders A1,B2 \
  --images \
  --tables \
  --pivots \
  --caches \
  --active-sheet tmp \
  --show-all-sheets \
  --clear-freeze \
  --clear-filter \
  --remove-image "Picture 1" \
  --remove-chart "Chart 1" \
  --move-image "Picture 1=B3" \
  --move-chart "Chart 1=F3" \
  --zoom 150 \
  --hide-gridlines \
  --clear-header-footer \
  --clear-print-area \
  --remove-link A1 \
  --clear-validation "A2:A3" \
  --unprotect \
  --remove-comment A1 \
  --remove-name _xlnm.Print_Area \
  --rename-name _xlnm.Print_Area=MyArea \
  --resize-image "Picture 1=100x50" \
  --resize-chart "Chart 1=400x300" \
  --row-breaks "10,20" \
  --print-titles "1:1" \
  --col-breaks "5,8" \
  --clear-breaks \
  --break-lines \
  --cell-values \
  --right-to-left \
  --clear-properties \
  --set-chart-title "Chart 1=New" \
  --set-formula "A2=SUM(A1:A2)" \
  --clear-formula A2 \
  --top-left B20 \
  --image-alt "Picture 1=Logo" \
  --replace-image "Picture 1=next.png" \
  --row-heights "2=30,3=25" \
  --hide-rows "2,3" \
  --custom-prop "Department=R&D" \
  --add-sheet Extra \
  --insert-column 2 \
  --set-cell "A2=hello" \
  --delete-rows "2" \
  --delete-column 1 \
  --insert-row 2 \
  --cell-format "A2=0.00" \
  --cell-font "A2=Arial" \
  --auto-filter "A1:B2" \
  --pivot PivotTable1 --pivot-range A5:B10 --pivot-source A1:B3 \
  --pivot-row Name --pivot-data Value \
  --sheets \
  --align-horizontal A1=center \
  --align-vertical A1=top \
  --wrap-text A1 \
  --style-font A1=Arial \
  --style-bold A1 \
  --style-fill A1=FFFF00 \
  --style-border A1 \
  --theme-accent FF0000 \
  --theme-font Arial \
  --hide-row 2 \
  --hide-column B \
  --chart-kind line \
  --chart-title Monthly \
  --chart-legend "Chart 1=bottom" \
  --chart-legend-color "Chart 1=654321" \
  --chart-title-color "Chart 1=102030" \
  --chart-axis-color "Chart 1=y:222222" \
  --chart-label-format "Chart 1=1:0.00" \
  --chart-legend-size "Chart 1=11.4" \
  --chart-legend-font "Chart 1=Arial" \
  --chart-title-size "Chart 1=14" \
  --chart-title-font "Chart 1=Calibri" \
  --chart-label-separator "Chart 1=1:; " \
  --chart-title-border "Chart 1=FF8800" \
  --chart-label-leaders "Chart 1=1:on" \
  --chart-label-legend-key "Chart 1=1:on" \
  --chart-label-series-name "Chart 1=1:on" \
  --chart-label-category-name "Chart 1=1:on" \
  --chart-label-percent "Chart 1=1:on" \
  --chart-label-bubble "Chart 1=1:on" \
  --chart-label-value "Chart 1=1:off" \
  --chart-label-font "Chart 1=1:Arial" \
  --chart-label-size "Chart 1=1:9.5" \
  --chart-label-border "Chart 1=1:112233" \
  --chart-label-fill "Chart 1=1:AABBCC" \
  --chart-label-width "Chart 1=1:2.25" \
  --chart-label-dash "Chart 1=1:dash" \
  --chart-label-alpha "Chart 1=1:40" \
  --chart-label-rotation "Chart 1=1:45" \
  --chart-label-wrap "Chart 1=1:off" \
  --chart-label-anchor "Chart 1=1:bottom" \
  --chart-label-align "Chart 1=1:right" \
  --chart-label-spacing "Chart 1=1:150" \
  --chart-label-char-spacing "Chart 1=1:2.5" \
  --chart-label-underline "Chart 1=1:on" \
  --chart-label-strike "Chart 1=1:on" \
  --chart-label-baseline "Chart 1=1:30" \
  --chart-label-bold "Chart 1=1:on" \
  --chart-label-italic "Chart 1=1:on" \
  --chart-label-text-alpha "Chart 1=1:60" \
  --chart-point-label "Chart 1=1:2:on" \
  --sparkline "data!B2:D2=>E2:line" \
  --sparkline-color "data:series:112233" \
  --clear-sparklines \
  --list-sparklines \
  --list-sparklines-json \
  --show-freeze \
  --show-cell-format "A2,B2" \
  --list-conditional-formats \
  --list-data-validations \
  --list-hyperlinks \
  --clear-defined-names \
  --list-tab-colors \
  --list-tables \
  --list-images \
  --list-charts \
  --list-pivots \
  --clear-conditional-formats "A2:A3" \
  --list-merges \
  --show-print-layout \
  --show-core-props \
  --list-sheet-visibility \
  --table-style "Records:TableStyleLight9" \
  --list-page-breaks \
  --list-pivot-caches \
  --clear-data-validations \
  --clear-all-conditional-formats \
  --clear-outlines \
  --clear-hyperlinks \
  --clear-comments \
  --set-comment-author "Ann" \
  --remove-table Records \
  --table-stripes "Records:cols" \
  --list-tables-json \
  --list-page-breaks-json \
  --list-conditional-formats-json \
  --list-data-validations-json \
  --list-hyperlinks-json \
  --remove-pivot P1 \
  --set-sheet-visibility "data:veryHidden" \
  --col-outline "2:2:hidden" \
  --row-outline "3:2" \
  --show-outline \
  --freeze-panes "1:1:B2" \
  --sparkline-markers "on" \
  --sparkline-width "1.5" \
  --sparkline-highlight "high=on,negative=on" \
  --sparkline-date-axis "on" \
  --sparkline-empty-cells "zero" \
  --sparkline-axis-range "0:10" \
  --sparkline-hidden "on" \
  --sparkline-axis-types "min=group,max=individual" \
  --sparkline-x-axis "on" \
  --show-sparkline-options \
  --clear-sparkline-options \
  --clear-sparkline-colors \
  --retarget-sparkline "0:data!B2:C2=>H2" \
  --remove-sparkline "0" \
  --sparkline-type "column" \
  --chart-axis-title "Chart 1=x:Group" \
  --chart-data-labels "Chart 1=on" \
  --chart-series-color "Chart 1=1:FF0000" \
  --chart-type "Chart 1=line" \
  --chart-series-name "Chart 1=1:Sales" \
  --chart-gridlines "Chart 1=y:off" \
  --chart-tick-labels "Chart 1=y:high" \
  --chart-axis-visible "Chart 1=y:off" \
  --chart-overlap "Chart 1=50" \
  --chart-gap-width "Chart 1=150" \
  --chart-plot-color "Chart 1=DDEEFF" \
  --chart-plot-border "Chart 1=FF0000" \
  --chart-error-bars "Chart 1=1:2.5" \
  --chart-area-border "Chart 1=123456" \
  --chart-bar-direction "Chart 1=horizontal" \
  --chart-smooth "Chart 1=on" \
  --chart-line-width "Chart 1=3" \
  --chart-marker "Chart 1=1:circle" \
  --chart-trendline "Chart 1=1:linear" \
  --chart-invert "Chart 1=1:on" \
  --chart-label-pos "Chart 1=1:outside-end" \
  --chart-crosses "Chart 1=x:max" \
  --chart-grid-color "Chart 1=y:FF0000" \
  --chart-grid-dash "Chart 1=y:dash" \
  --chart-label-color "Chart 1=1:112233" \
  --chart-categories "data!$A$2:$A$3" \
  --chart-series "data!$B$2:$B$3" \
  --link "A1=https://example.com" \
  --comment "A1=first note" \
  --comment-author Alice \
  --tab-color FFFF0000 \
  --outline-row "2:1:hidden" \
  --orientation landscape \
  --paper-size 9 \
  --fit-to-width 1 \
  --scale 85 \
  --margin-left 0.5 \
  --margin-top 0.6 \
  --header "&C report" \
  --footer "&L csvx" \
  --merge "A1:B1" \
  --hide-sheet Sheet1 \
  --title "Quarterly report" \
  --author csvx
```

- 规则用 `;` 分隔，每条 `列 操作符 值 : 颜色`；
- 操作符 `>` `<` `>=` `<=` `=` `!=`；
- 颜色 `red/amber/green/blue`；
- 写成 Excel `cellIs` 条件格式（`dxf` + `conditionalFormatting`），
  不是静态涂色；
- `--no-freeze` 省略表头冻结行；
- `--no-auto-filter` 省略表头筛选；
- `--data-validation` 写下拉列表，格式 `列:值1,值2,值3`；重复列/空列表/非 xlsx 退出 2；
- `--data-validation-prompt` 写选中提示，格式 `列:标题|正文`；列须已有验证；
- `--data-validation-error` 写错误提示，格式同上；
- `--data-validation-blank` 允许空白单元格通过验证；
- `--data-validation-whole` 写整数区间验证，格式 `列:最小值,最大值`（可单边留空）；
- `--data-validation-decimal` 写小数区间验证，格式同上；
- 整数/小数验证与列表、自定义公式互斥；提示/错误/空白开关对它们同样生效；
- `--data-validation-error-style` 指定错误对话框样式，格式 `列:stop|warning|information`；列须已有验证；
- `--data-validation-date` 写日期区间验证，`列:起始,结束`（ISO 日期，内部转 Excel 序列号）；
- `--data-validation-time` 写时间区间验证，`列:起始,结束`（`HH:MM`，内部转 0–1 天小数）；
- `--data-validation-range` 列表源用单元格区域引用，格式 `列:区域`（如 `$A$2:$A$10`），与内联值互斥；
- 与 `--conditional-formats` 同用 `--highlight-text` 可把规则还原成可复用的 `--highlight` 文本（仅 cellIs 与四色）；
- `--hide-sheet` 在单文件 xlsx 导出后把指定 sheet 设为 hidden（可重复）；
- `--merge` 在单文件 xlsx 导出后写合并区域（`A1:B1`，可重复/逗号分隔）；目录多 sheet 暂不支持；
- `--title`/`--author` 在单文件 xlsx 导出后写入 docProps/core.xml（目录多 sheet 暂不支持）；
- `--margin-left/right/top/bottom/header/footer` 在单文件 xlsx 导出后写 pageMargins；
- `--orientation`/`--paper-size`/`--fit-to-width`/`--fit-to-height`/`--scale` 在单文件 xlsx 导出后写 pageSetup；
- `--header`/`--footer` 在单文件 xlsx 导出后写 oddHeader/oddFooter；
- `--outline-row` 在单文件 xlsx 导出后写行大纲层级（ROW:LEVEL[:hidden[:collapsed]]）；
- `--tab-color` 在单文件 xlsx 导出后给该 sheet 标签着色（6/8 位十六进制）；
- `--comment`/`--comment-author` 在单文件 xlsx 导出后写单条或多条批注（CELL=TEXT）；
- `--link` 在单文件 xlsx 导出后写单元格 URL 超链接（CELL=URL）；
- `--chart-label-color` 在单文件 xlsx 导出后设数据标签字色；
- `--chart-grid-dash` 在单文件 xlsx 导出后设网格线虚实样式；
- `--chart-grid-color` 在单文件 xlsx 导出后设网格线颜色；
- `--chart-crosses` 在单文件 xlsx 导出后设坐标轴交叉点；
- `--chart-label-pos` 在单文件 xlsx 导出后设系列数据标签位置；
- `--chart-invert` 在单文件 xlsx 导出后开/关系列负值反转；
- `--chart-trendline` 在单文件 xlsx 导出后给系列加趋势线；
- `--chart-marker` 在单文件 xlsx 导出后设系列数据点标记；
- `--chart-line-width` 在单文件 xlsx 导出后设系列线宽（磅）；
- `--chart-smooth` 在单文件 xlsx 导出后开/关折线平滑；
- `--chart-bar-direction` 在单文件 xlsx 导出后切横向/纵向柱；
- `--chart-area-border` 在单文件 xlsx 导出后设图表区边框色；
- `--chart-error-bars` 在单文件 xlsx 导出后给系列加固定值误差线；
- `--chart-plot-border` 在单文件 xlsx 导出后设绘图区边框色；
- `--chart-plot-color` 在单文件 xlsx 导出后设绘图区底色；
- `--chart-gap-width` 在单文件 xlsx 导出后设柱状图间隙宽度；
- `--chart-overlap` 在单文件 xlsx 导出后设柱状图重叠百分比；
- `--chart-axis-visible` 在单文件 xlsx 导出后隐藏/显示坐标轴；
- `--chart-tick-labels` 在单文件 xlsx 导出后设刻度标签位置；
- `--chart-gridlines` 在单文件 xlsx 导出后开关坐标轴网格线；
- `--chart-series-name` 在单文件 xlsx 导出后改系列名；
- `--chart-type` 在单文件 xlsx 导出后切柱/折线；
- `--chart-series-color` 在单文件 xlsx 导出后设系列纯色；
- `--chart-data-labels` 在单文件 xlsx 导出后开/关数据标签；
- `--chart-axis-title` 在单文件 xlsx 导出后设坐标轴标题；
- `--sparkline-type` 在单文件 xlsx 导出后把迷你图类型切换为 LINE/COLUMN/WIN-LOSS；
- `--remove-sparkline` 在单文件 xlsx 导出后按索引删除迷你图；
- `--retarget-sparkline` 在单文件 xlsx 导出后改写第 N 条迷你图的源区间与落点单元格；
- `--clear-sparkline-colors` 在单文件 xlsx 导出后移除组内颜色覆盖；
- `--clear-sparkline-options` 在单文件 xlsx 导出后把迷你图组选项恢复到默认；
- `--show-sparkline-options` 在单文件 xlsx 导出后打印迷你图组选项一行（含 series/negative/axis 颜色）；
- `--sparkline-x-axis` 在单文件 xlsx 导出后开/关迷你图横轴；
- `--sparkline-axis-types` 在单文件 xlsx 导出后设迷你图轴类型（min=/max= 的 group 或 individual）；
- `--sparkline-hidden` 在单文件 xlsx 导出后开/关隐藏行列数据的绘制；
- `--sparkline-axis-range` 在单文件 xlsx 导出后钉住迷你图纵轴（MIN:MAX，可用 - 省略一侧）；
- `--sparkline-empty-cells` 在单文件 xlsx 导出后设空单元格策略（GAP/ZERO/SPAN）；
- `--sparkline-date-axis` 在单文件 xlsx 导出后开/关迷你图日期轴；
- `--sparkline-highlight` 在单文件 xlsx 导出后开/关迷你图高亮（high/low/first/last/negative）；
- `--sparkline-width` 在单文件 xlsx 导出后设迷你图线宽（0.25–6 磅，须在标记之前）；
- `--sparkline-markers` 在单文件 xlsx 导出后开/关迷你图标记（ON/OFF）；
- `--freeze-panes` 在单文件 xlsx 导出后设置冻结窗格（X:Y:CELL，可加 sheet 前缀 SHEET:X:Y:CELL）；
- `--row-outline` 按 `INDEX:LEVEL[:hidden]` 设置行大纲；
- `--col-outline` 按 `INDEX:LEVEL[:hidden]` 设置列大纲；`--show-outline` 打印行列大纲；
- `--set-sheet-visibility` 按 `SHEET:visible|hidden|veryHidden` 设置表状态（可重复）；
- `--remove-pivot` 删除同名透视表及其缓存（可重复）；
- `--list-hyperlinks-json` 以 JSON 行输出超链接（cell/target/display/internal）；
- `--retarget-link "CELL=URL"` 改写已有外链目标（内部链接或不存在时报错）；
- `--set-comment-text "CELL=TEXT"` 改写已有批注文字（单元格无批注时报错）；
- `--list-data-validations-json` 以 JSON 行输出 DV 规则（column/kind/operator/formula1/formula2）；
- `--clear-tab-colors` 清空全部工作表标签色（无标签色时报错）；
- `--remove-tab-color SHEET` 只清除该工作表标签色（无标签色时报错）；
- `--remove-conditional-rule "A2:A3:1"` 按区间+优先级删除单条 CF 规则（不匹配时报错）；
- `--list-conditional-formats-json` 以 JSON 行输出 CF 规则（range/rule_type/operator/value/color）；
- `--list-page-breaks-json` 以 JSON 输出分页（`{"rows":[…],"cols":[…]}`）；
- `--list-tables-json` 以 JSON 行输出表格（name/range/sheet/style/row_stripes/col_stripes/column_count/columns/auto_filter/totals_row_shown/totals_row_count）；`totalsRowCount` 缺失时为 null；
- `--table-stripes` 按 `TABLE:rows|cols|both|none` 写条纹；
- `--remove-table` 删除同名表格（连同表格部件与表关系，可重复）；
- `--set-comment-author` 改写现有批注作者（`--comment-author` 仍用于写入新批注）；
- `--clear-comments` 清空全部批注（无批注时报错退出 1）；
- `--clear-hyperlinks` 清空全部超链接（无链接时报错退出 1）；
- `--clear-outlines` 清空全部行/列大纲级别（无大纲时报错退出 1）；
- `--clear-all-conditional-formats` 清空整表条件格式（无 CF 时报错退出 1）；
- `--clear-data-validations` 清空整表数据验证（无 DV 时报错退出 1）；
- `--list-pivot-caches` 列出透视缓存（`cache_id source_range field_count`）；
- `--list-page-breaks` 打印手动分页（`rows=… cols=…`）；
- `--table-style` 按 `TABLE:STYLE` 改写表格样式（可重复）；
- `--list-sheet-visibility` 列出 sheet 与状态（visible/hidden/veryHidden）；
- `--show-core-props` 打印 title/creator/created/modified；
- `--show-print-layout` 打印 printArea 与页边距；
- `--list-merges` 列出合并区域；
- `--clear-conditional-formats` 清掉指定范围的条件格式；
- `--list-pivots` 列出透视表（`name range sheet`）；
- `--list-charts` 列出图表（`kind title sheet`）；
- `--list-images` 列出图片（`sheet anchor name`）；
- `--list-tables` 列出表格（`name range sheet style row_stripes col_stripes`，条纹位为 `rows`/`cols` 或 `-`）；
- `--list-tab-colors` 列出 sheet 与标签颜色（`sheet ARGB`）；
- `--clear-page-margins` 删除页边距元素，让 Excel 回落默认值（无页边距时报错）；
- `--clear-defined-names` 在单文件 xlsx 导出后移除全部定义名（无定义名时报错）；
- `--remove-defined-name NAME` 只移除指定定义名（可重复；名字不存在时报错）；
- `--add-defined-name "NAME=VALUE"` 写入/覆盖一条定义名（可重复）；
- `--rename-defined-name "OLD=NEW"` 重命名定义名（可重复）；
- `--defined-name-scope SHEET` 让同批 `--add-defined-name` 写入该表作用域（表不存在时报错）；
- `--list-hyperlinks` 列出超链接（`cell target`）；
- `--list-data-validations` 列出数据验证（column/kind/operator/公式1）；
- `--list-conditional-formats` 列出条件格式规则（range/type/operator/value）；
- `--show-cell-format`（支持 `A1:B3` 区间） 打印指定单元格的数字格式码（`A2=0.00%`），可加 sheet 前缀 `SHEET:A2,B2`；
- `--show-freeze` 打印冻结窗格（x/y split 与 topLeftCell）；可带 sheet 名指定表；
- `--list-sparklines-json` 输出 JSON 数组（index/source/target/kind），index 与删除/重定位一致；
- `--list-sparklines` 在单文件 xlsx 导出后回读并打印带索引的迷你图清单（`0: 源 -> 落点 [类型]`）；
- `--clear-sparklines` 在单文件 xlsx 导出后清空迷你图；
- `--sparkline-color` 在单文件 xlsx 导出后改迷你图配色（SHEET:TARGET:HEX，TARGET 见核心 8 类）；
- `--sparkline` 在单文件 xlsx 导出后写迷你图（SHEET!RANGE=>TARGET:LINE/COLUMN/WIN-LOSS）；
- `--chart-point-label` 在单文件 xlsx 导出后开/关指定数据点的标签（NAME=SERIES:POINT:ON/OFF）；
- `--chart-label-text-alpha` 在单文件 xlsx 导出后设标签文字透明度（0–100%）；
- `--chart-label-italic` 在单文件 xlsx 导出后开/关标签斜体；
- `--chart-label-bold` 在单文件 xlsx 导出后开/关标签粗体；
- `--chart-label-baseline` 在单文件 xlsx 导出后设标签基线偏移（-100..100%）；
- `--chart-label-strike` 在单文件 xlsx 导出后开/关标签删除线；
- `--chart-label-underline` 在单文件 xlsx 导出后开/关标签下划线；
- `--chart-label-char-spacing` 在单文件 xlsx 导出后设标签字符间距（-10..10 磅）；
- `--chart-label-spacing` 在单文件 xlsx 导出后设标签行距（50–300%）；
- `--chart-label-align` 在单文件 xlsx 导出后设标签水平对齐（left/center/right/justify）；
- `--chart-label-anchor` 在单文件 xlsx 导出后设标签垂直对齐（top/center/bottom）；
- `--chart-label-wrap` 在单文件 xlsx 导出后开/关标签自动换行（wrap=none/square）；
- `--chart-label-rotation` 在单文件 xlsx 导出后设标签旋转角度（-180..180）；
- `--chart-label-alpha` 在单文件 xlsx 导出后设标签边框透明度（1–100%）；
- `--chart-label-dash` 在单文件 xlsx 导出后设标签边框线型（solid/dash/dot/dashdot/longdash/longdashdot/sysdash/sysdot）；
- `--chart-label-width` 在单文件 xlsx 导出后设标签边框线宽（磅，0.25–6）；
- `--chart-label-fill` 在单文件 xlsx 导出后设标签填充色；
- `--chart-label-border` 在单文件 xlsx 导出后设标签边框色；
- `--chart-label-size` 在单文件 xlsx 导出后设标签字号（磅）；
- `--chart-label-font` 在单文件 xlsx 导出后设标签字体名；
- `--chart-label-value` 在单文件 xlsx 导出后开/关标签数值；
- `--chart-label-bubble` 在单文件 xlsx 导出后开/关标签气泡大小；
- `--chart-label-percent` 在单文件 xlsx 导出后开/关标签百分比；
- `--chart-label-category-name` 在单文件 xlsx 导出后开/关标签分类名；
- `--chart-label-series-name` 在单文件 xlsx 导出后开/关标签系列名；
- `--chart-label-legend-key` 在单文件 xlsx 导出后开/关标签图例键；
- `--chart-label-leaders` 在单文件 xlsx 导出后开/关标签引导线；
- `--chart-title-border` 在单文件 xlsx 导出后设标题边框色；
- `--chart-label-separator` 在单文件 xlsx 导出后设标签分隔符；
- `--chart-title-font` 在单文件 xlsx 导出后设标题字体名；
- `--chart-title-size` 在单文件 xlsx 导出后设标题字号（磅）；
- `--chart-legend-font` 在单文件 xlsx 导出后设图例字体名；
- `--chart-legend-size` 在单文件 xlsx 导出后设图例字号（磅）；
- `--chart-label-format` 在单文件 xlsx 导出后设数据标签数字格式码；
- `--chart-axis-color` 在单文件 xlsx 导出后设坐标轴字体色；
- `--chart-title-color` 在单文件 xlsx 导出后设标题字体色；
- `--chart-legend-color` 在单文件 xlsx 导出后设图例字体色；
- `--chart-legend` 在单文件 xlsx 导出后设图例位置；
- `--chart-kind`/`--chart-title`/`--chart-categories`/`--chart-series` 在单文件 xlsx 导出后添加柱状/折线图；
- `--hide-row`/`--hide-column` 在单文件 xlsx 导出后隐藏行与整列；
- `--theme-accent`/`--theme-font` 在单文件 xlsx 导出后写主题强调色与字体；
- `--style-font`/`--style-bold`/`--style-fill`/`--style-border` 在单文件 xlsx 导出后设置单元格字体/加粗/填充/边框；
- `--align-horizontal`/`--align-vertical`/`--wrap-text` 在单文件 xlsx 导出后设置对齐与换行；
- `--sheets` 读取工作表 tab 次序（按 1-based 序号输出）；
- pivot 前缀参数 在单文件 xlsx 导出后写入数据透视表；
- `--auto-filter` 在单文件 xlsx 导出后设筛选区域；
- `--cell-font` 在单文件 xlsx 导出后给单元格设字体名；
- 核心 API `xlsx_set_cell_number_format` 也接受 `A2:B3` 区间 token（与 CLI 一致）；
- `--cell-format`（支持 `A1:B3=0.00%` 区间） 在单文件 xlsx 导出后给单元格设数字格式；
- `--insert-row` 在单文件 xlsx 导出后插入空白行并下移；
- `--delete-column` 在单文件 xlsx 导出后删除列并左移；
- `--delete-rows` 在单文件 xlsx 导出后删除行并上移；
- `--set-cell` 在单文件 xlsx 导出后改写单元格文本值；
- `--insert-column` 在单文件 xlsx 导出后插入空白列并右移；
- `--add-sheet` 在单文件 xlsx 导出后追加空白工作表；
- `--custom-prop` 在单文件 xlsx 导出后写自定义文档属性；
- `--remove-custom-prop NAME`
- `--custom-prop-date NAME=2026-05-06T00:00:00Z`
- `--default-col-width 12.5`
- `--default-row-height 18.5`
- `--add-page-break ROW`
- `--select-cell B5`（支持区域 `B5:D9`、多区域 `A1,B5:D9`）写 sheetView 的 activeCell/sqref，按 `--sheet` 定位表；
- `--sheet-view`（可配 `--json`）输出 `active_cell` 与 `selection_ref`（sqref 原文）；
- `--auto-row-height` 按每行最长内容估算行高（10 字符/行 × 15，clamp 15–409）；
- `--auto-width` 按首表内容估算列宽写入 `<cols>`（8–60，配合 --col-width 时显式值优先）；
- `--freeze-cols N` 冻结前 N 列（等价 `--freeze-panes N:0:{列字母}1`；与 --freeze-rows/--freeze-panes 互斥）；
- `--freeze-rows N` 冻结前 N 行（等价 `--freeze-panes 0:N:A{N+1}`；与 --freeze-cols/--freeze-panes 互斥）；
- `--clear-sheet-format` 移除 sheetFormatPr 的默认列宽/行高，回落 Excel 默认；
- `--sheet-format`（可配 `--json`）读取默认列宽/行高，不产出文件；支持 `--sheet NAME` 与 `--all-sheets`；也按 `--sheet` 写入默认值；
- `--custom-prop-bool NAME=true|false` 写布尔型自定义属性（`vt:bool`，保留既有属性原样）；
- `--custom-prop-num NAME=42.5` 写数值型自定义属性（`vt:r8`，非数值退 2）；
- `--custom-props`（可配 `--json`）列出全部自定义属性 name=value，不产出文件；
- `--remove-custom-prop NAME` 删除一个自定义属性（属性不存在退 1）；
- `--hide-rows` 在单文件 xlsx 导出后批量隐藏行；
- `--row-heights` 在单文件 xlsx 导出后按行号设行高；
- `--replace-image` 在单文件 xlsx 导出后替换图片文件；
- `--image-alt` 在单文件 xlsx 导出后设图片替代文字；
- `--top-left` 在单文件 xlsx 导出后设滚动锚点单元格；
- `--clear-formula` 在单文件 xlsx 导出后清除单元格公式；
- `--set-formula` 在单文件 xlsx 导出后按单元格写公式串；
- `--set-chart-title` 在单文件 xlsx 导出后改图表标题；
- `--clear-properties` 在单文件 xlsx 导出后清空文档属性；
- `--right-to-left` 在单文件 xlsx 导出后设右到左阅读顺序；
- `--cell-values` 读取单元格文本/数值，支持 json；
- `--break-lines` 读取行/列分页符（rowBreaks/colBreaks），支持 json；
- `--col-breaks` 在单文件 xlsx 导出后写列分页符（逗号分隔列号）；
- `--print-titles` 在单文件 xlsx 导出后写打印标题（可省略 sheet 前缀）；
- `--clear-breaks` 在单文件 xlsx 导出后清除行/列分页符；
- `--row-breaks` 在单文件 xlsx 导出后写行分页符（逗号分隔行号）；
- `--resize-chart` 在单文件 xlsx 导出后按名称调整图表尺寸（像素 1–10000）；
- `--resize-image` 在单文件 xlsx 导出后按名称调整图片尺寸（像素 1–10000）；
- `--rename-name` 在单文件 xlsx 导出后重命名定义名称；
- `--remove-name` 在单文件 xlsx 导出后按名称移除定义名称；
- `--remove-comment` 在单文件 xlsx 导出后按单元格移除批注；
- `--unprotect` 在单文件 xlsx 导出后移除工作表保护；
- `--clear-validation` 在单文件 xlsx 导出后按 sqref 移除数据验证；
- `--remove-link` 在单文件 xlsx 导出后按单元格移除超链接；
- `--clear-print-area` 在单文件 xlsx 导出后清除打印区域；
- `--clear-header-footer` 在单文件 xlsx 导出后清除页眉页脚；
- `--show-gridlines` 重新打开网格线（与 `--hide-gridlines` 互斥）；
- `--hide-gridlines` 在单文件 xlsx 导出后隐藏网格线；
- `--zoom` 在单文件 xlsx 导出后设置视图缩放（10–400）；
- `--move-chart` 在单文件 xlsx 导出后移动图表锚点；
- `--move-image` 在单文件 xlsx 导出后移动图片锚点到指定单元格；
- `--remove-chart` 在单文件 xlsx 导出后按图表名移除嵌入图表；
- `--remove-image` 在单文件 xlsx 导出后按图片名移除嵌入图片；
- `--clear-filter` 在单文件 xlsx 导出后取消自动筛选；
- `--clear-freeze` 在单文件 xlsx 导出后取消表头冻结；
- `--show-all-sheets` 在单文件 xlsx 导出后恢复所有隐藏工作表；
- `--active-sheet` 在单文件 xlsx 导出后设置活动工作表；
- `--caches` 读取 pivot 缓存 cacheId/源区域/字段/记录数；
- `--pivots` 读取数据透视表名称/cacheId/区域；
- `--tables` 读取表格对象的名称/区域/列名；
- `--images` 读取嵌入图片的名称/锚点与 media 路径；
- `--borders` 读取指定单元格的边框有无、线型与颜色；
- `--align` 读取指定单元格的水平/垂直对齐与自动换行；
- `--check-text-edge` 在单文件 xlsx 导出后加开头/结尾文本规则；
- `--check-text` 在单文件 xlsx 导出后加文本包含条件格式规则；
- `--check-above` 在单文件 xlsx 导出后加高于平均条件格式规则；
- `--check-duplicate` 在单文件 xlsx 导出后加重复值条件格式规则；
- `--check-top` 在单文件 xlsx 导出后加前 N 项条件格式规则；
- `--check-icon` 在单文件 xlsx 导出后给区域加条件格式图标集；
- `--check-rule`/`--clear-checks` 在单文件 xlsx 导出后写入/清除条件格式规则；
- `--delete-sheet` 在单文件 xlsx 导出后删除指定工作表（至少保留 1 个）；
- `--copy-sheet` 在单文件 xlsx 导出后复制工作表 SOURCE 到新名 NEW；
- `--unmerge` 在单文件 xlsx 导出后按区域拆分合并单元格；
- `--table`/`--table-range` 在单文件 xlsx 导出后写入表格对象（列名取首行）；
- `--image` 在单文件 xlsx 导出后嵌入本地 PNG/JPEG/GIF 图片到指定锚点；
- `--border` 在单文件 xlsx 导出后设置单元格四边框 `CELL=STYLE:RRGGBB`；
- `--rename-sheet` 在单文件 xlsx 导出后把 OLD 工作表改名为 NEW 并改写公式引用；
- `--font-color` 在单文件 xlsx 导出后设置单元格字体颜色；
- `--styles` 读取指定单元格的字体/加粗/斜体/填充/边框（单元格引用逗号分隔）；
- `--theme` 读取工作簿主题配色（slot/rgb）与 major/minor 字体；
- `--hidden` 读取隐藏的行号与列字母，支持 sheet/all-sheets/json；
- `--charts` 读取嵌入图表（kind/title/series），支持 sheet/all-sheets/json；
- `--dimension` 读取每个 sheet 的已用区域（range/rows/cols）；
- `--names` 读取工作簿定义名称（name/value/scope/hidden）；
- `--links` 读取单元格超链接（cell/target/display/internal），支持 sheet/all-sheets/json；
- `--comments` 读取单元格批注（cell/author/text），支持 sheet/all-sheets/json；
- `--tabs` 输出每个 sheet 的标签颜色（无颜色为 null/空）；
- `--outline` 读取行/列大纲分组层级（outlineLevel/hidden/collapsed）；
- `--header-footer` 读取页眉页脚文本（odd/even/first），支持 sheet/all-sheets/json；
- `--print-area` 在单文件 xlsx 导出后写打印区域 definedName；`--print-layout` 读取打印区域与页边距；
- `--page-setup` 读取页面方向/纸张/缩放，支持 sheet/all-sheets/json；`--json` 另给 `paper_size_name`（Letter/A3/A4/A5… 常见 ECMA-376 代码，未知为 null）；
- `--properties` 读取 docProps/core.xml 标题/作者/创建/修改时间；
- `--visibility` 读取 workbook 每个 sheet 的 visible/hidden/veryHidden 状态；
- `--heights` 读取 xlsx 显式行高与 customHeight，支持 sheet/all-sheets/json；
- `--widths` 读取 xlsx 列宽与 customWidth，支持 sheet/all-sheets/json；
- `--merged` 读取 xlsx 合并单元格区域，支持 sheet/all-sheets/json；
- `--headers` 读取 xlsx 首表头行（列字母 + 名称），支持 sheet/all-sheets/json；
- `--sheet-view` 读取 xlsx 冻结窗格行/列与 autoFilter 范围，支持 sheet/all-sheets/json；
- `--conditional-formats` 读取 xlsx 条件格式（range/type/operator/value/ARGB 颜色），支持 sheet/all-sheets/json；
- `--formulas` 读取 xlsx 的公式文本与缓存值（不做重算），可配 `--sheet`/`--all-sheets`/`--json`；
- 与 `--validations` 同用 `--checks` 会把列表/整数/小数验证转成可复用的 `validate --check` 规则文本；
- `--validations` 读取 xlsx 的数据验证；文本用表头名显示列，JSON 同时给 `column`（字母）与 `header`（表头名）；日期/时间边界从序列号投影回 ISO/时分秒（列/类型/operator/公式/提示/错误样式），可配 `--sheet`/`--all-sheets`/`--json`；
- `--protect-sheet` 写工作表保护（对象/场景受限，不设密码）；
- `--number-format-raw` 原样保留任意自定义格式码到 xlsx `formatCode`（不做渲染解释，≤255 字符）；
- `--number-format` 支持颜色前缀（`[Red]`、`[Blue]` 等 8 色）并写入 formatCode；
- `--clear-workbook-protection` 移除 workbookProtection（无保护退 1）；
- `--set-workbook-protection "lockStructure,lockWindows"`（也支持 `lockRevision`）（可配 `--workbook-password-hash AABB`）写入 workbookProtection；
- `--workbook-protection`（可配 `--json`）读取 workbookProtection 的 lock_structure/lock_windows/password_protected；
- `--protection` 读取 xlsx 的 sheetProtection 四标志（可配 `--all-sheets`、`--json`），不产出文件；
- `--clear-protection-password` 移除密码属性但保持工作表保护（无密码退 1）；
- `--set-protection-hash AABB` 直接写入预计算哈希（须 4 位大写十六进制，否则退出 1）；
- `--protect-unlock-actions "formatCells"` 解除指定动作的锁定（表仍保持保护）；
- `--protect-lock-actions "formatCells,sort"` 在 `--protect-sheet` 后按动作名锁定（未知动作退出 1）；
- `--protection --json` 同时输出 `password_hash`（无密码为 null）与 `password_hash_valid`（4 位大写十六进制）；
- `--protection --json` 额外输出 `supported_actions`（全部可锁动作名，供 `--protect-lock-actions` 使用）；
- `--protection --json` 额外输出 `locked_actions`（formatCells/sort 等被锁定动作）；
- `--col-width` 指定列宽，格式 `列:宽度`，宽度 0.5–255；目录多 sheet 时每 sheet 应用同一宽度；
- `--number-format` 目录多 sheet 时每 sheet 应用同一列格式；
- `--protect-sheet-allow-objects` / `--protect-sheet-allow-scenarios` 放行对象/场景操作（objects/scenarios=0）；
- `--protect-sheet-password` 写 Excel 兼容的保护密码哈希（1–15 位 ASCII），可与 `--protect-sheet` 并用。
  缺失验证/缺 `|`/重复列/非 xlsx 均退出 2；
- 目录→workbook 不支持 `--highlight`。

## 尚未实现

- 合并单元格、样式复制；
- 其他自定义数字格式（分数 `# ?/?`、`?/?`、百分比 `#,##0.0%`、经过时间 `[h]:mm:ss` 已支持）；
- 公式写入（只写值，不写公式）。

## 报表 xlsx

`csvx report data.csv --spec spec.csv --format xlsx -o report.xlsx` 支持
`summary`、`columns`、`rows`、`datecounts` 四类 section，各写一张 sheet；
`datecounts,base_time:status` 生成日期 + 第二维，例如每个日期各状态的请求数；`quality`、`groups`、
`chart`、`compare` 仍走 Markdown/HTML。`--out` 必须以 `.xlsx` 结尾（或用
`--format xlsx` 显式指定）。

## 日期

严格 `YYYY-MM-DD` 自动写成 Excel 日期单元格（内置格式 14），`YYYY-MM-DDTHH:MM:SS` 写成带时间小数的日期，`HH:MM[:SS]` 在时间格式列写成当天小数；导入时按 `cellXfs` 的日期/时间格式还原；`@` 文本格式写成带样式 inlineStr，非 ISO 文本保持原样；`[h]:mm:ss` 经过时间格式写成累计小时序列（1.5 = 36:00:00），导入保持数值不猜日期。

## 边界

- 不做宏/VBA；
- 不重算 Excel 公式；
- 不把 xlsx 作为内部存储格式；CSV 仍是源格式。
- `--list-images`（含 `--list-images-json`：sheet/anchor/name/media/width_emu/height_emu/anchor_mode/alt_text）；
- `--list-charts-json`（sheet/kind/title/series_count/series）；
