# XLSX 读写引擎决策（本地后台优先）

> 结论：目前读路径仍是自写最小解析；面向“Excel 99%”目标，建议把读路径迁到
> calamine，写路径保留。迁移需要离线依赖/供应链审批，尚未执行。

## 1. 先澄清“官方库”

- 微软没有发布 Rust 版 Excel/OpenXML SDK；Excel 官方接口是 COM/OpenXML（.NET/Java 等）。
- `calamine` 是社区维护的 Rust 读取库（MIT），不是微软官方；`rust_xlsxwriter` 是社区写库。
- 因此不存在“用官方库”这个选项；只有“用成熟社区库”与“自写最小解析”的取舍。

## 2. 当前实现

`crates/core/src/xlsx.rs`：

- 写：ZIP + OOXML 最小写出，流式单 sheet，表头冻结、列宽、条件格式、日期；
- 读：共享字符串、inlineStr、缓存公式值、内置 + 常见自定义日期、sheet 大小写、
  合并左上值、空行跳过、16384 列 / 1,048,576 总行（1,048,575 数据行）上限；
- 错误：无缓存公式值、坏共享索引、超行/列均显式报错，不静默造值；
- 公式：`xlsx_formulas` 读回公式文本与缓存值（不重算）；`--formulas` 检测模式；
- 批注检测：`--comments` 输出 cell/author/text；
- 批注导出：`--comment`/`--comment-author` 写单条或多条；
- 行/列隐藏检测：`--hidden` 输出隐藏行与列；
- 主题检测：`--theme` 输出配色与字体；
- 主题导出：`--theme-accent`/`--theme-font` 写主题强调色与字体；
- 单元格样式导出：`--style-font/--style-bold/--style-fill/--style-border`；
- 单元格样式检测：`--styles` 输出字体/填充/边框；
- 对齐导出：`--align-horizontal/--align-vertical/--wrap-text`；
- 对齐检测：`--align` 输出水平/垂直对齐与换行；
- 单元格对齐：`xlsx_cell_alignment` 读、`xlsx_set_cell_alignment` 写对齐与自动换行；
- 边框检测：`--borders` 输出线型与颜色；
- 边框导出：`--border` 写四边线型与颜色；
- 边框：`xlsx_set_cell_border` 写线型/颜色，CellStyle 回读 border_style/color；
- 字体颜色导出：`--font-color` 写单元格字色；
- 字体颜色：`xlsx_set_font_color` 写字色（CellStyle 同步回读 color）；
- 单元格样式：`xlsx_cell_styles` 读、`xlsx_set_cell_styles` 写字体/填充/边框；
- 工作表顺序检测：`--sheets` 输出 tab 次序；
- 工作表重命名 CLI：`--rename-sheet`；
- 工作表删除 CLI：`--delete-sheet`；
- 公式写入：`xlsx_set_cell_formula`；
- 图片替代文字：`xlsx_image_alt_text`/`xlsx_set_image_alt_text`；
- 网格虚线 CLI：`--chart-grid-dash`；
- 网格虚线：`xlsx_set_chart_gridline_dash`；
- 网格线色 CLI：`--chart-grid-color`；
- 网格线色：`xlsx_set_chart_gridline_color`；
- 轴交叉点 CLI：`--chart-crosses`；
- 轴交叉点：`xlsx_set_chart_axis_crosses`；
- 标签分隔符 CLI：`--chart-label-separator`；
- 标签分隔符：`xlsx_set_chart_data_label_separator`；
- 标签字色透明度：`xlsx_set_chart_data_label_text_alpha`；
- 迷你图标记 CLI：`--sparkline-markers`；
- 迷你图空格 CLI：`--sparkline-empty-cells`；
- 迷你图日期轴 CLI：`--sparkline-date-axis`；
- 迷你图选项颜色：read_sparkline_options 含六色；CLI 印三色；
- 迷你图类型切换：API+CLI；win_loss 回读；
- 迷你图类型切换：`xlsx_set_sparkline_type`；
- 迷你图删除：API+CLI；
- 迷你图删除：`xlsx_remove_sparkline`；
- 迷你图跨表复制：`xlsx_copy_sparklines`；
- 迷你图重定位：API+CLI；
- 迷你图重定位：`xlsx_retarget_sparkline`；
- 迷你图颜色清除：API+CLI；
- 迷你图颜色清除：`xlsx_clear_sparkline_colors`；
- 迷你图选项清除：`xlsx_clear_sparkline_options`；
- 迷你图选项 CLI：`--show-sparkline-options`／`--clear-sparkline-options`；
- 迷你图选项回读：`xlsx_read_sparkline_options`；
- 迷你图横轴 CLI：`--sparkline-x-axis`；
- 迷你图横轴：`xlsx_set_sparkline_display_x_axis`；
- 迷你图轴类型 CLI：`--sparkline-axis-types`；
- 迷你图轴类型：`xlsx_set_sparkline_axis_types`；
- 迷你图隐藏行 CLI：`--sparkline-hidden`；
- 迷你图隐藏行：`xlsx_set_sparkline_display_hidden`；
- 迷你图范围 CLI：`--sparkline-axis-range`；
- 迷你图纵轴范围：`xlsx_set_sparkline_axis_range`；
- 迷你图空格策略：`xlsx_set_sparkline_empty_cells`；
- 迷你图日期轴：`xlsx_set_sparkline_date_axis`；
- 迷你图标记 CLI：`--sparkline-highlight`；
- 迷你图高/低标记：`xlsx_set_sparkline_highlight`；
- 迷你图线宽 CLI：`--sparkline-width`；
- 迷你图线宽：`xlsx_set_sparkline_line_weight`；
- 迷你图回读 CLI：`--list-sparklines`；
- 迷你图标记：`xlsx_set_sparkline_markers`；
- 迷你图清除 CLI：`--clear-sparklines`；
- 迷你图回读：`xlsx_read_sparklines`；
- 迷你图配色 CLI：`--sparkline-color`；
- 迷你图清除：`xlsx_clear_sparklines`；
- 迷你图样式：`xlsx_set_sparkline_style`；
- 迷你图 CLI：`--sparkline`；
- 迷你图：`xlsx_add_sparkline`；
- 单点标签 CLI：`--chart-point-label`；
- 单点标签：`xlsx_set_chart_point_label`；
- 标签斜体 CLI：`--chart-label-italic`；
- 标签斜体：`xlsx_set_chart_data_label_italic`；
- 标签粗体 CLI：`--chart-label-bold`；
- 标签粗体：`xlsx_set_chart_data_label_bold`；
- 标签基线偏移 CLI：`--chart-label-baseline`；
- 标签基线偏移：`xlsx_set_chart_data_label_baseline`；
- 标签删除线 CLI：`--chart-label-strike`；
- 标签删除线：`xlsx_set_chart_data_label_strike`；
- 标签下划线 CLI：`--chart-label-underline`；
- 标签下划线：`xlsx_set_chart_data_label_underline`；
- 标签字符间距 CLI：`--chart-label-char-spacing`；
- 标签字符间距：`xlsx_set_chart_data_label_char_spacing`；
- 标签行距 CLI：`--chart-label-spacing`；
- 标签行距：`xlsx_set_chart_data_label_line_spacing`；
- 标签水平对齐 CLI：`--chart-label-align`；
- 标签水平对齐：`xlsx_set_chart_data_label_alignment`；
- 标签垂直对齐 CLI：`--chart-label-anchor`；
- 标签垂直对齐：`xlsx_set_chart_data_label_anchor`；
- 标签换行 CLI：`--chart-label-wrap`；
- 标签换行：`xlsx_set_chart_data_label_wrap`；
- 标签旋转 CLI：`--chart-label-rotation`；
- 标签旋转：`xlsx_set_chart_data_label_rotation`；
- 标签透明度 CLI：`--chart-label-alpha`；
- 标签透明度：`xlsx_set_chart_data_label_border_alpha`；
- 标签线型 CLI：`--chart-label-dash`；
- 标签线型：`xlsx_set_chart_data_label_border_dash`；
- 标签线宽 CLI：`--chart-label-width`；
- 标签线宽：`xlsx_set_chart_data_label_border_width`；
- 标签填充 CLI：`--chart-label-fill`；
- 标签填充：`xlsx_set_chart_data_label_fill`；
- 标签边框 CLI：`--chart-label-border`；
- 标签边框：`xlsx_set_chart_data_label_border`；
- 标签字号 CLI：`--chart-label-size`；
- 标签字号：`xlsx_set_chart_data_label_size`；
- 标签字体名 CLI：`--chart-label-font`；
- 标签字体名：`xlsx_set_chart_data_label_font`；
- 标签数值 CLI：`--chart-label-value`；
- 标签数值：`xlsx_set_chart_data_label_value`；
- 标签气泡大小 CLI：`--chart-label-bubble`；
- 标签气泡大小：`xlsx_set_chart_data_label_bubble_size`；
- 标签百分比 CLI：`--chart-label-percent`；
- 标签百分比：`xlsx_set_chart_data_label_percent`；
- 标签分类名 CLI：`--chart-label-category-name`；
- 标签分类名：`xlsx_set_chart_data_label_category_name`；
- 标签系列名 CLI：`--chart-label-series-name`；
- 标签系列名：`xlsx_set_chart_data_label_series_name`；
- 标签图例键 CLI：`--chart-label-legend-key`；
- 标签图例键：`xlsx_set_chart_data_label_legend_key`；
- 标签引导线 CLI：`--chart-label-leaders`；
- 标签引导线：`xlsx_set_chart_data_label_leader_lines`；
- 标题边框 CLI：`--chart-title-border`；
- 标题边框：`xlsx_set_chart_title_border`；
- 标题字体名 CLI：`--chart-title-font`；
- 标题字体名：`xlsx_set_chart_title_font`；
- 标题字号 CLI：`--chart-title-size`；
- 标题字号：`xlsx_set_chart_title_size`；
- 图例字体名 CLI：`--chart-legend-font`；
- 图例字体名：`xlsx_set_chart_legend_font`；
- 图例字号 CLI：`--chart-legend-size`；
- 图例字号：`xlsx_set_chart_legend_size`；
- 标签格式 CLI：`--chart-label-format`；
- 标签格式：`xlsx_set_chart_data_label_format`；
- 轴字色 CLI：`--chart-axis-color`；
- 轴字色：`xlsx_set_chart_axis_color`；
- 标题字色 CLI：`--chart-title-color`；
- 标题字色：`xlsx_set_chart_title_color`；
- 图例字色 CLI：`--chart-legend-color`；
- 图例字色：`xlsx_set_chart_legend_color`；
- 文本首尾 CLI：`--check-text-edge`；
- 图表区框 CLI：`--chart-area-border`；
- 图表区框：`xlsx_set_chart_area_border`；
- 系列误差线 CLI：`--chart-error-bars`；
- 系列误差线：`xlsx_set_chart_error_bars`；
- 绘图区边框 CLI：`--chart-plot-border`；
- 绘图区边框：`xlsx_set_chart_plot_border`；
- 标签字色 CLI：`--chart-label-color`；
- 标签字色：`xlsx_set_chart_data_label_color`；
- 标签位置 CLI：`--chart-label-pos`；
- 标签位置：`xlsx_set_chart_data_label_position`；
- 负值反转 CLI：`--chart-invert`；
- 负值反转：`xlsx_set_chart_invert_negative`；
- 系列趋势线 CLI：`--chart-trendline`；
- 系列趋势线：`xlsx_add_chart_trendline`；
- 系列标记 CLI：`--chart-marker`；
- 系列标记：`xlsx_set_chart_marker`；
- 系列线宽 CLI：`--chart-line-width`；
- 系列线宽：`xlsx_set_chart_line_width`；
- 系列平滑线 CLI：`--chart-smooth`；
- 系列平滑线：`xlsx_set_chart_smooth`；
- 条形方向 CLI：`--chart-bar-direction`；
- 条形方向：`xlsx_set_chart_bar_direction`；
- 绘图区底色 CLI：`--chart-plot-color`；
- 绘图区底色：`xlsx_set_chart_plot_area_color`；
- 图表间隙宽度 CLI：`--chart-gap-width`；
- 图表间隙宽度：`xlsx_set_chart_gap_width`；
- 图表重叠 CLI：`--chart-overlap`；
- 图表重叠：`xlsx_set_chart_overlap`；
- 轴显示开关 CLI：`--chart-axis-visible`；
- 轴显示开关：`xlsx_set_chart_axis_visible`；
- 刻度标签位置 CLI：`--chart-tick-labels`；
- 刻度标签位置：`xlsx_set_chart_tick_labels`；
- 图表网格线 CLI：`--chart-gridlines`；
- 图表网格线：`xlsx_set_chart_gridlines`；
- 图表系列名 CLI：`--chart-series-name`；
- 图表系列名称：`xlsx_set_chart_series_name`；
- 图表类型切换 CLI：`--chart-type`；
- 图表类型切换：`xlsx_set_chart_type`；
- 图表系列颜色 CLI：`--chart-series-color`；
- 图表系列颜色：`xlsx_set_chart_series_color`；
- 图表数据标签 CLI：`--chart-data-labels`；
- 图表数据标签：`xlsx_set_chart_data_labels`；
- 图表轴标题 CLI：`--chart-axis-title`；
- 图表轴标题：`xlsx_set_chart_axis_title`；
- 图表图例位置 CLI：`--chart-legend`；
- 图表图例位置：`xlsx_set_chart_legend`；
- 自动筛选写入 CLI：`--auto-filter`；
- 自动筛选写入：`xlsx_set_auto_filter`；
- 字体名设置 CLI：`--cell-font`；
- 字体名设置：`xlsx_set_cell_font_name`；
- 数字格式设置 CLI：`--number-format`；
- 数字格式设置：`xlsx_set_cell_number_format`；
- 插入空行 CLI：`--insert-row`；
- 插入空行：`xlsx_insert_rows`；
- 删除列 CLI：`--delete-column`；
- 删除列 API：`xlsx_delete_column`；
- 单元格值回读 CLI：`--cell-values`；
- 单元格值回读：`xlsx_cell_values`；
- 删除行 CLI：`--delete-rows`；
- 删除行 API：`xlsx_delete_rows`（不调整公式引用）；
- 单元格值更新 CLI：`--set-cell`；
- 单元格值更新：`xlsx_set_cell_value`；
- 插入空列 CLI：`--insert-column`；
- 插入空列：`xlsx_insert_column`（不调整公式引用）；
- 空白表追加 CLI：`--add-sheet`；
- 空白表追加：`xlsx_add_empty_sheet`；
- 自定义文档属性 CLI：`--custom-prop`；
- 自定义文档属性：`xlsx_custom_properties`/`xlsx_set_custom_property`；
- 行隐藏设置 CLI：`--hide-rows`；
- 行隐藏设置：`xlsx_set_hidden_rows`；
- 批量行高 CLI：`--row-heights`；
- 批量行高：`xlsx_set_row_heights`；
- 图片替换 CLI：`--replace-image`；
- 图片替换：`xlsx_replace_image`；
- 图片替代文字 CLI：`--image-alt`；
- 视图锚点 CLI：`--top-left`；
- 视图锚点：`xlsx_sheet_top_left_cell`/`xlsx_set_sheet_top_left_cell`；
- 公式清除 CLI：`--clear-formula`；
- 公式清除：`xlsx_clear_cell_formula`；
- 公式写入 CLI：`--set-formula`；
- 图表标题更新 CLI：`--set-chart-title`；
- 图表标题更新：`xlsx_set_chart_title`；
- 文档属性清除 CLI：`--clear-properties`；
- 文档属性清除：`xlsx_clear_core_properties`；
- 阅读顺序 CLI：`--right-to-left`；
- 阅读顺序：`xlsx_sheet_right_to_left`/`xlsx_set_sheet_right_to_left`；
- 分页符回读 CLI：`--break-lines`；
- 列分页符 CLI：`--col-breaks`；
- 列分页符读写：`xlsx_col_breaks`/`xlsx_set_col_breaks`；
- 打印标题 CLI：`--print-titles`；
- 打印标题读写：`xlsx_print_titles`/`xlsx_set_print_titles`；
- 分页符 CLI：`--row-breaks`；
- 分页符读写：`xlsx_row_breaks`/`xlsx_set_row_breaks`；
- 图表尺寸调整 CLI：`--resize-chart`；
- 图表尺寸调整：`xlsx_resize_chart`；
- 图片尺寸调整 CLI：`--resize-image`；
- 图片尺寸调整：`xlsx_resize_image`；
- 定义名称重命名 CLI：`--rename-name`；
- 定义名称重命名：`xlsx_rename_defined_name`；
- 定义名称删除 CLI：`--remove-name`；
- 定义名称删除：`xlsx_remove_defined_name`；
- 批注删除 CLI：`--remove-comment`；
- 批注删除：`xlsx_remove_comment`；
- 工作表保护移除 CLI：`--unprotect`；
- 工作表保护移除：`xlsx_clear_sheet_protection`；
- 数据验证删除 CLI：`--clear-validation`；
- 数据验证删除：`xlsx_remove_data_validation`；
- 超链接删除 CLI：`--remove-link`；
- 超链接删除：`xlsx_remove_hyperlink`；
- 打印区域清除 CLI：`--clear-print-area`；
- 打印区域清除：`xlsx_clear_print_area`；
- 页眉页脚清除 CLI：`--clear-header-footer`；
- 页眉页脚清除：`xlsx_clear_header_footer`；
- 网格线显示 CLI：`--hide-gridlines`；
- 网格线显示：`xlsx_sheet_gridlines`/`xlsx_set_sheet_gridlines`；
- 视图缩放 CLI：`--zoom`；
- 视图缩放：`xlsx_sheet_zoom`/`xlsx_set_sheet_zoom`；
- 图表重定位 CLI：`--move-chart`；
- 图表重定位：`xlsx_move_chart`；
- 图片重定位 CLI：`--move-image`；
- 图片重定位：`xlsx_move_image`；
- 图表删除 CLI：`--remove-chart`；
- 图表删除：`xlsx_remove_chart`；
- 图片删除 CLI：`--remove-image`；
- 图片删除：`xlsx_remove_image`；
- 自动筛选清除 CLI：`--clear-filter`；
- 自动筛选清除：`xlsx_clear_auto_filter`；
- 冻结窗格清除 CLI：`--clear-freeze`；
- 冻结窗格清除：`xlsx_clear_freeze_panes`；
- 取消隐藏全部 CLI：`--show-all-sheets`；
- 取消隐藏全部：`xlsx_show_all_sheets`；
- 标签颜色清除：`xlsx_clear_sheet_tab_colors`；
- 活动工作表 CLI：`--active-sheet`；
- 活动工作表：`xlsx_active_sheet`/`xlsx_set_active_sheet`；
- pivotCache 检测：`--caches`；
- pivotCache 回读：`xlsx_pivot_caches`；
- 数据透视表写出 CLI：pivot 前缀参数；
- 数据透视表写出：`xlsx_add_pivot_table`；
- 数据透视表检测：`--pivots`；
- 数据透视表回读：`xlsx_pivot_tables`；
- 条件格式写清：`xlsx_add_conditional_format`/`xlsx_clear_conditional_formats`、`--check-rule`/`--clear-checks`；
- 条件格式清除：`xlsx_clear_conditional_formats`；
- 工作表删除：`xlsx_delete_sheet`；
- 工作表复制 CLI：`--copy-sheet`；
- 工作表复制：`xlsx_copy_sheet` 复制单元格内容；
- 工作表重命名：`xlsx_rename_sheet` 改名并改写公式引用；
- 工作表顺序：`xlsx_move_sheet` 调整 tab 次序；
- 主题：`xlsx_theme` 读、`xlsx_set_theme` 写 clrScheme 配色与字体方案；
- 行/列隐藏：`xlsx_set_hidden_lines`/`--hide-row`/`--hide-column` 隐藏指定行与整列；
- 图表导出：chart 前缀参数添加柱状/折线图；
- 图表：`xlsx_charts`/`--charts` 读嵌入图表，`xlsx_add_chart` 写基础柱状/折线图；
- 区域：`--dimension` 检测；`xlsx_sheet_dimension` 读已用区域（dimension 缺失时推导）；
- 名称写入：`xlsx_set_defined_name` 写/替换（支持局部表）；
- 名称：`xlsx_defined_names`/`--names` 读工作簿定义名称；
- 超链接导出：`--link` 写单元格 URL；
- 超链接：`xlsx_hyperlinks`/`--links` 读、`xlsx_set_hyperlinks` 写外部 URL 与内部 location；
- 批注：`xlsx_comments` 读、`xlsx_set_comments` 写 comments/VML/rels；
- 标签：`xlsx_sheet_tab_colors` 读、`--tabs` 检测、`--tab-color`/`xlsx_set_sheet_tab_colors` 写工作表标签颜色；
- 分组：`xlsx_outline` 读、`xlsx_set_row_outlines`/`--outline-row` 写行 outlineLevel，`--outline` 检测；
- 打印：`xlsx_page_setup` 读（`--page-setup`）/`xlsx_set_page_setup` 写页面方向/纸张/缩放，`xlsx_print_layout` 读打印区域与页边距；
- 表头：`xlsx_header_names` 读回首行列字母与名称，`--headers` 直接检测，`--validations`/`--checks` 复用；
- 合并：`xlsx_merged_ranges` 读回，`write_sheets_with_merges`/`xlsx_set_merge_cells` 写出，`--merged` 检测/`--merge` 导出；
- 隐藏/属性：`xlsx_hidden_layout` 读隐藏行列，`xlsx_sheet_visibility` 读 sheet 状态（`--visibility`），`write_sheets_with_visibility` 写隐藏状态，`xlsx_core_properties` 读 docProps，`write_sheets_with_properties`/`xlsx_set_core_properties` 写，`--properties` 检测，`--title`/`--author` 导出时写入；
- 列宽/行高：`xlsx_column_widths`、`xlsx_row_heights` 读回，`write_sheets_with_heights` 写行高；`--widths` 检测列宽、`--heights` 检测行高；
- 视图：`xlsx_sheet_view` 读回 frozen_rows/columns 与 autoFilter；`--sheet-view` 检测；
- 条件格式：`xlsx_conditional_formats` 读回 range/type/operator/value/ARGB；`--highlight-text` 还原规则文本；`--conditional-formats` 检测；多 sheet 写入器含 dxfs；
- 验证：列表/自定义公式/整数与小数区间（`type=whole|decimal`，between 或单边）；
  errorStyle 三态 stop/warning/information；回读 `xlsx_data_validations`；
  `--validations` 检测模式（sheet/all-sheets/json）；列表源可为内联值或区域引用；
- 保护：密码哈希、objects/scenarios 粒度、`xlsx_sheet_protection` 与 `xlsx_protection_map` 读回；
  检测健壮性矩阵 `convert_protection_robustness_matrix`（未知 sheet/默认首表/JSON 顺序/非 xlsx/损坏 ZIP/空工作簿）。

## 3. 为什么曾经自写

- 早期只需要最小读取，避免新增解析依赖和离线包体积；
- 错误语义必须可控（不能把缺失缓存公式值变成空字符串）；
- 现有 `zip` 已能读容器，手写只补 XML 子集。

## 4. 为什么现在建议 calamine

| 维度 | 自写解析 | calamine |
|---|---|---|
| 共享字符串/日期/合并 | 子集，需自行补 | 覆盖更广、成熟 |
| xlsx 变体/容错 | 每个边界自己维护 | 社区长期打磨 |
| 错误语义 | 完全可控 | 需要适配层 |
| 依赖/离线包 | 无新增 | 需 vendor + License/供应链审查 |
| 写路径 | 已有、测试覆盖 | 不必替换 |

## 5. 迁移方案（待批准）

1. 只替换读路径：`read_xlsx_to_csv` 内部改用 calamine；
2. 保留外层错误映射：无缓存公式值、坏索引、行列上限仍明确报错；
3. 写路径继续用现有 `xlsx.rs`；
4. 把 calamine 及其依赖 vendor 进离线包，更新 `verify_dist`/release manifest；
5. 用现有 fixture 矩阵回归：共享字符串、日期/日期时间、合并、空行、sheet 大小写、
   无缓存公式、超限。

## 6. 当前状态

- 迁移**未执行**：新增 crate 属于离线依赖/供应链决策，等用户明确批准；
- 自写路径继续维护，新增边界测试先钉住行为；
- 不新增前端，商业化（定价/License/企业包）暂缓。

## 7. 当前覆盖矩阵（2026-11-26）

| 输入/边界 | 当前行为 | 测试 |
|---|---|---|
| 共享字符串 | 索引解析，越界报错 | `reads_shared_strings_and_cached_formula_values`、`a_missing_shared_string_index_is_an_error_not_an_empty_cell` |
| 缓存公式值 | number/string/boolean 读缓存值 | `reads_shared_strings_and_cached_formula_values`、`cached_string_and_boolean_formula_values_are_read` |
| 无缓存公式值 | 明确报错，不写空值 | `formula_without_a_cached_value_is_an_error`、CLI `convert_reports_a_formula_without_a_cached_value` |
| 内置日期样式 | serial → `YYYY-MM-DD` | `iso_dates_are_written_as_excel_date_cells` |
| 1900 闰日 | serial 60 输出 Excel 的 1900-02-29 假闰日 | `date_serials_carry_time_fractions_and_time_only_cells` |
| 1904 日期系统 | `workbookPr date1904` 按 1904 纪元换算 | `date_serials_carry_time_fractions_and_time_only_cells` |
| 自定义日期/时间 | 常见 token；日期时间/纯时间 | `custom_date_number_formats_are_recognized`、`date_serials_carry_time_fractions_and_time_only_cells`、`custom_time_formats_are_recognized_and_render_as_clock` |
| 合并单元格 | 只输出存储的左上值，不展开 | `merged_cells_keep_the_stored_top_left_value_without_inventing_others`、CLI `convert_keeps_a_merged_cell_top_left_only` |
| 空行 | 跳过 | `table_from_rows_skips_empty_rows_and_enforces_the_limit`、CLI `convert_skips_empty_xlsx_rows` |
| 冻结/筛选开关 CLI | `convert --no-freeze`、`--no-auto-filter` 单/多 sheet 生效 | `header_freeze_can_be_disabled` + `multi_sheet_export_can_skip_header_freeze` + `options_can_disable_freeze_and_filter_with_formats` |
| 表头冻结开关 | 默认冻结首行；`csv_to_xlsx_without_freeze` 省略 `<pane>` | `header_freeze_can_be_disabled` |
| 数据验证下拉 | `csv_to_xlsx_with_validations` 写多列 `dataValidations`/`formula1`；每列 255 字符 | `data_validation_lists_are_written_as_dropdowns` |
| 表头自动筛选 | 每个有数据的 sheet 输出 `<autoFilter ref="A1:最后一列最后行"/>`；可选关闭 | `conditional_rules_support_top_and_bottom_ranks` + `auto_filter_can_be_disabled` |
| 条件格式 dxf 去重 | 相同颜色规则复用同一 `dxfId`，`dxfs count` 为唯一颜色数 | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 日期周期 | `--highlight` 支持 `today/yesterday`、`last7/30Days`、`this/last/nextWeek`、`this/last/nextMonth`，导出 `timePeriod` | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 iconSet | 支持 `amount:iconSet`（默认 3TrafficLights1）或 value 选 3Symbols/3Arrows/3Arrows2/3Flags/3Stars；未知预设报错 | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 duplicate/unique | `--highlight` 支持 `amount:duplicate:brown`、`unique:navy`，导出 duplicateValues/uniqueValues | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 above/belowAverage | `--highlight` 支持 `amount:aboveAverage:teal`、`belowAverage`，导出 `AVERAGE(列)` 公式 | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 notContainsText | 支持 `amount:notContains:zz`（非空），导出 `ISERROR(SEARCH(...))`；引号/XML 均转义 | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 between | 支持 `between` / `notBetween`，恰好两边界；数值直出，文本加引号并转义 XML | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 blank/nonblank | `--highlight` 支持 `amount:blank:gray`、`nonblank:cyan`，导出 containsBlanks/notContainsBlanks | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 begins/ends | 支持 `beginsWith:12`、`endsWith:00`（非空），LEFT/RIGHT 公式，引号/XML 均转义（含 `&`） | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 dataBar | 支持 `amount:dataBar:#FF0000`，颜色必填且 #RRGGBB，导出 `dataBar` 最小/最大 | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 containsText | 支持 `amount:contains:00`（非空），导出 `containsText` + `SEARCH`；引号 `""`、XML `&amp;/&lt;/&gt;` 正确转义 | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 ColorScale | 支持 `scale2`（2 色）/`scale3`（3 色），颜色数匹配且均须 #RRGGBB，导出 `colorScale` + `percentile` 50 | `conditional_rules_support_top_and_bottom_ranks` |
| 条件格式 Top/Bottom | `--highlight` 支持 `top2`、`bottom1`、`top50%`、`bottom25%`，导出 `top10`/`bottom10`（可带 `percent`） | `conditional_rules_support_top_and_bottom_ranks` |
| 导入格式元数据 | `xlsx_column_formats` 读 header + 首数据行样式；`convert book.xlsx --formats [--json] [--all-sheets]` 打印列格式（JSON 含 sheet/column_index） | `column_formats_are_read_back_from_export_styles`、`formats_prints_the_xlsx_header_format_codes` |
| CLI 数字格式 | `--number-format "amount:#,##0.00;rate:0.0%"` 接线到导出样式 | `convert_xlsx_can_apply_per_column_number_formats` |
| 数字格式导出 | `write_sheets_with_formats` 把 Decimal/Percent/Currency/DateTime 映射为 numFmt + 单元格样式 | `formats_are_mapped_into_export_styles_and_round_trip` |
| 全 sheet 导出 | `--all-sheets` 每张 sheet 一个 CSV，含 hidden | `convert_extracts_every_xlsx_sheet_to_a_directory`、`convert_all_sheets_includes_hidden_ones` |
| sheet 名 | 大小写不敏感；默认跳过 hidden | `reads_a_named_sheet`、`hidden_sheets_are_not_selected_by_default` |
| 列上限 | >16384 拒绝 | `a_cell_beyond_excels_column_limit_is_an_error` |
| 行上限 | 解析中限制，表头单独计 | `sheet_rows_stops_before_an_unbounded_worksheet`、`table_from_rows_skips_empty_rows_and_enforces_the_limit` |
| inlineStr | 有 `<is>` 解析；空 body 视为空单元格 | xlsx fixture 与 `convert_imports_xlsx_shared_strings_and_sheets` |

## 8. 实测（2026-11-26，release）

```text
200,000 行 × 10 列，CSV 6.8 MB → xlsx 8.3 MB
导出 1.4–2.0 s；导回 CSV 0.93–0.96 s；round-trip 字节一致
复现：scripts/bench_xlsx_roundtrip.sh
```

1,000,000 行 × 10 列（CSV ≈34 MB，xlsx 43.5 MB）：
导出 7.18 s；导回 8.04 s；round-trip 字节一致；仍在 Excel 1,048,576 行上限内（含表头）。
导入峰值内存实测 53 MB（macOS `/usr/bin/time -l`）：worksheet XML 未压缩 402 MB，
改为 zip entry 逐块解压 + 行级解析 + 流式 CSV，不再整表载入；此前 1.02 GB。

同 200k 数据集在优化前导回需 240–295 s。原因是每个 cell/attribute 都重新编译正则；
改为线性标签扫描 + 手工属性解析 + `OnceLock` 缓存值正则后降到 0.93 s，差异约 250×。

`convert` 是用户可跑的入口；`read_xlsx_to_csv` 的错误会保留为 stderr，失败不写输出文件。
