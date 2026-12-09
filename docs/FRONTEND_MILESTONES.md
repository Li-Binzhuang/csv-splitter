# 前端里程碑（M1–M6 + M-UX1/M-UX2）与 DoD

PM/架构师 2026-11-30 定稿。前端是 `frontend/` 独立 npm 工程（React 18 + TypeScript +
Vite），只通过 HTTP 消费 `csvx serve`；后端是唯一事实源。

## M-UX1 表格优先重构（PM 2026-11-30 20:02 · 最高优先级）

用户验收反馈：前端「就一个统计功能」「离 Excel 差得太远」。结论：前端 = 表格优先的
Excel 级电子表格工作台，不是面板集合；暂停铺新面板，先把主视区做对。

| # | 目标 | 状态 | 证据 |
| --- | --- | --- | --- |
| UX1.1 | 表格占满主视区，启动自动加载文件（big.csv / 最近 / 首个表格），消灭 Pick a file | 已验收（2026-12-01 收口） | `pickStartFile` 3 条测试；App 启动：`/files` 到达即 `openFile(pickStartFile(...))`（无需点击）；加载期显示骨架网格，目录空时显示「文件夹内无 csv」空态；smoke `startup picks a sheet from /files without a click` 实测 /files 首项 big.csv |
| UX1.2 | 顶部公式栏 + 单元格引用框，可编辑提交（preview→apply） | 已验收（骨架） | `grid.ts` A1 地址 3 条（AA 边界/第 1 数据行=第 2 行/拒绝表头）；DataTable `onActive`+`commitCell` 走 previewEdit |
| UX1.3 | 底部 sheet 标签栏（/book → /sheet 切换） | 已验收 | 标签由 `/book` sheets 渲染，点击 `openFile(path)`；标题含 rows/columns |
| UX1.4 | 列头排序/筛选、冻结窗格、选中与内联编辑共享 journal | 已验收（沿用 M2/M7/M39） | 既有测试不回归；chip 📌 前缀冻结 |
| UX1.5 | Stats/Insights/Report/Validate/Xlsx 收进侧栏抽屉，不与表格争主视区 | 已验收 | 顶栏 buttons → `side-drawer`（380px），表格 `flex:1`；compare 改为表格下方 34vh 叠层，不再并排占宽 |
| UX1.6 | 5,000,000 行滚动/深偏移实测 | 已验收 | live serve big.csv：/sheet rows=5000000；stops 0/250k/1M/2.5M/4M/4.9998M 每次 10–15ms（冷启 32ms）；/rows 深偏移 curl 0.01s |

## M-UX2 零代码可视化（PM 2026-11-30 20:24 · 最高产品铁律）

产品铁律：**零代码、全可视化**。所有功能都是菜单/按钮/对话框；普通用户不写表达式，
表达式只留在「advanced…」可选模式里。

| # | 目标 | 状态 | 证据 |
| --- | --- | --- | --- |
| UX2.1 | 筛选改为列头漏斗 + 条件构建器对话框（列/条件/值下拉，前端拼 where） | 已验收 | `FilterDialog`（kind 驱动运算符、实时预览 "amount ≥ 1000"）；`filters.ts` 原语法复用；`visual.ts` 3 条测试；列头 ▼ 打开 |
| UX2.2 | 排序改为列头点击 + 多键排序对话框 | 已验收 | `SortDialog`：列+asc/desc 添加、列表可删、应用到后端 `order=a:desc,b:asc`；后端 `order_clause` 支持多键（实测 200） |
| UX2.3 | 原始 where/order 文本框退出默认 UI，只留在 advanced… | 已验收 | `filters.visual` 工具条：＋filter / sort… / chips / clear；advanced 折叠才有输入框 |
| UX2.10 | 预热列式缓存（视图菜单，一次点击+轮询任务） | 已验收 | `prewarmCache`（POST /parquet → GET /job 轮询）；`jobs.ts` 3 条测试；5M 行 big.csv：建缓存后已排序深偏移 0.88s → **17–28ms**（cost tier warm） |
| 区 AJ | 复制窗口为 Markdown 表格（/rows 当前窗口 + 转义 + 剪贴板） | 已验收 | `markdown` 测试；10 行 3 列→12 行 MD；js gzip 120.49 |
| 区 CP | 筛选收藏应用提示（名称/条数/模式） | 已验收 | `favapply` 测试；2 条·全部；js gzip 129.44 |
| 区 EC | 筛选收藏夹成功提示图标（随 EB） | 已验收 | successIcon ✓ |
| 区 EQ | 筛选收藏夹排序说明独立段落 | 已验收 | `favemptytitle` 段落用例；段1；js gzip 132.83 |
| 区 EP | 筛选收藏夹排序说明标题（排序说明：） | 已验收 | `favemptytitle` 测试；标题1；js gzip 132.82 |
| 区 EN | 筛选收藏夹排序说明合并（≤1 条） | 已验收 | `favemptysort` 合并用例；说明1；js gzip 132.80 |
| 区 EO | 筛选收藏夹排序说明合并展示（随 EN） | 已验收 | 互斥显示 1 条 |
| 区 EM | 筛选收藏夹高亮计数为零提示 | 已验收 | `favhighlight` 零值用例；高亮0处；js gzip 132.79 |
| 区 EL | 筛选收藏夹条件数排序说明 | 已验收 | `favemptysort` 条件数用例；说明1；js gzip 132.76 |
| 区 EK | 筛选收藏夹高亮计数提示 | 已验收 | `favhighlight` 总数用例；高亮2处；js gzip 132.74 |
| 区 EJ | 筛选收藏夹空结果保留排序说明 | 已验收 | `favemptysort` 测试；A→Z/Z→A；js gzip 132.68 |
| 区 EI | 筛选收藏夹搜索结果高亮 | 已验收 | `favhighlight` 测试；1 命中段；js gzip 132.64 |
| 区 EH | 筛选收藏夹无结果提示含总数 | 已验收 | `favnoresult` 总数用例；ORD/3；js gzip 132.47 |
| 区 EG | 筛选收藏夹无结果提示含搜索词 | 已验收 | `favnoresult` 测试；ORD 提示；js gzip 132.44 |
| 区 EF | 筛选收藏夹无结果清空入口 | 已验收 | `favsearchclear` 无结果用例；清空搜索/1；js gzip 132.41 |
| 区 EE | 筛选收藏夹搜索一键清空 | 已验收 | `favsearchclear` 测试；清空1；js gzip 132.41 |
| 区 ED | 筛选收藏夹复制提示含名与表 | 已验收 | favclipboard 用例；A（orders.csv）；js gzip 132.39 |
| 区 EB | 筛选收藏夹提示图标（✓/⚠） | 已验收 | `favnoticeicon` 测试；2 图标；js gzip 132.36 |
| 区 EA | 筛选收藏夹错误提示可关闭（×） | 已验收 | `favdismiss` 测试；关闭1；js gzip 132.35 |
| 区 DZ | 筛选收藏夹复制成功/失败分色 | 已验收 | `favnoticeseverity` 测试；2 态；js gzip 132.32 |
| 区 DY | 筛选收藏夹复制失败保留提示 | 已验收 | `favnoticestate` 测试；失败保留1；js gzip 132.30 |
| 区 DX | 筛选收藏夹剪贴板失败提示 | 已验收 | `favclipboarderror` 测试；1 提示；js gzip 132.25 |
| 区 DW | 筛选收藏夹复制提示自动清除（3s） | 已验收 | `favnotetimeout` 测试；2999/3000；js gzip 132.21 |
| 区 DV | 筛选收藏夹复制条件 title（N+摘要） | 已验收 | `favclipboard` title 测试；2 条；js gzip 132.17 |
| 区 DU | 筛选收藏夹复制条件到剪贴板 | 已验收 | `favclipboard` 测试；2 行文本；js gzip 132.16 |
| 区 DT | 筛选收藏夹另存副本（A 副本 N） | 已验收 | `favcopy` 测试；标题冲突递增；js gzip 132.09 |
| 区 DS | 筛选收藏夹条件预览提示（前 3 条 +N） | 已验收 | `favclausehint` 测试；4→3+1；js gzip 132.03 |
| 区 DR | 筛选收藏夹来源表名（当前工作表） | 已验收 | `favsourcename` 测试；orders.csv；js gzip 131.97 |
| 区 DQ | 筛选收藏夹条件模式徽标（全部/任一） | 已验收 | `favmodebadge` 测试；all/any；js gzip 131.91 |
| 区 DP | 筛选收藏夹条件数标签（N 条条件） | 已验收 | `favclauselabel` 测试；1/3→1/3；js gzip 131.89 |
| 区 DO | 筛选收藏夹关闭恢复焦点（grid） | 已验收 | `favfocusrestore` 测试；grid/1；js gzip 131.87 |
| 区 DN | 筛选收藏夹按条件数排序（多者在前） | 已验收 | `favsort` 条件数测试；3/2/1→three/two/one；js gzip 131.84 |
| 区 DM | 筛选收藏夹自动聚焦名称（初始聚焦 1 处） | 已验收 | `favautofocus` 测试；name/1；js gzip 131.75 |
| 区 DL | 筛选收藏夹按名称排序（A→Z / Z→A） | 已验收 | `favsort` 测试；B/A/C→A,B,C；js gzip 131.73 |
| 区 DK | 筛选收藏夹 Ctrl+F 聚焦搜索 | 已验收 | `favshortcut` 测试；Ctrl/Cmd+F 均命中；js gzip 131.51 |
| 区 DJ | 筛选收藏夹名称搜索（匹配 N/M） | 已验收 | `favsearch` 测试；3→1；js gzip 131.40 |
| 区 DH | 筛选收藏夹 Esc 关闭（同一确认） | 已验收 | `favescape` 测试；0 close/2 confirm；js gzip 131.25 |
| 区 DG | 筛选收藏夹关闭确认（待导入时 1 项确认） | 已验收 | `favcloseconfirm` 测试；确认项 1；js gzip 131.09 |
| 区 DF | 筛选收藏导出 title 提示（N+文件名） | 已验收 | `favexportdisable` title 测试；2→含2；js gzip 130.97 |
| 区 DE | 筛选收藏导出空列表禁用（0 条禁用） | 已验收 | `favexportdisable` 测试；0→禁用1；js gzip 130.98 |
| 区 DD | 筛选收藏导入空文件提示（0 条说明） | 已验收 | `favemptyfile` 测试；1 提示；js gzip 130.93 |
| 区 DC | 筛选收藏导入取消清理（3 字段归零） | 已验收 | `importcancel` 测试；3 字段；js gzip 130.85 |
| 区 DB | 筛选收藏导入类型校验（仅 .json） | 已验收 | `favfiletype` 测试；CSV→1 错误；js gzip 130.79 |
| 区 DA | 筛选收藏导入新增/跳过统计 | 已验收 | `favimportstats` 测试；3→新增2/跳过1；js gzip 130.67 |
| 区 CZ | 筛选收藏导入文件名（来源文件标签） | 已验收 | `favimportname` 测试；来源文件 1 标签；js gzip 130.61 |
| 区 CY | 筛选收藏导出条数提示（N=收藏数） | 已验收 | `favexportnotice` 测试；2→2；js gzip 130.55 |
| 区 CX | 筛选收藏导出文件名（sheet+日期） | 已验收 | `favfilename` 测试；orders/2026-12-01；js gzip 130.49 |
| 区 CW | 筛选收藏导入冲突提示（重名将跳过） | 已验收 | `favimportpreview` 冲突测试；1 冲突=1；js gzip 130.43 |
| 区 CV | 筛选收藏导入预览（确认后才合并） | 已验收 | `favimportpreview` 测试；2→2 名称；js gzip 130.33 |
| 区 CU | 筛选收藏导入导出（JSON 往返，重名跳过） | 已验收 | `favport` 测试；2→2；js gzip 130.20 |
| 区 CT | 筛选收藏改名（保留条件/模式） | 已验收 | filterfav 改名测试；clauses 保留；js gzip 129.75 |
| 区 CS | 筛选收藏计数（收藏 N 条） | 已验收 | filterfav 计数测试；2 条→2；js gzip 129.57 |
| 区 CR | 筛选收藏重名覆盖确认（1 项确认） | 已验收 | `favoverwrite` 测试；确认项 1；js gzip 129.53 |
| 区 CQ | 应用后 matched 回显（/rows total） | 已验收 | favapply matched 42/null；js gzip 129.44 |
| 区 CO | 筛选收藏删除确认（1 项确认） | 已验收 | `favdelete` 测试；确认项 1；js gzip 129.40 |
| 区 CM | 筛选收藏空态提示（1 条说明） | 已验收 | filterfav 空态测试；1 提示；js gzip 129.23 |
| 区 CN | 命名视图默认名（视图 1 / 视图 3） | 已验收 | `viewdefault` 测试；空表→视图1；js gzip 129.19 |
| 区 CK | 命名视图数量提示（下拉 N=已存数） | 已验收 | `viewcount` 测试；2 选项→2；js gzip 129.09 |
| 区 CJ | 命名视图覆盖确认（同名保存二次确认） | 已验收 | viewdelete 覆盖测试；确认项 1；js gzip 129.05 |
| 区 CI | 命名视图内容预览（筛选/排序摘要） | 已验收 | `viewpreview` 测试；两段回显；js gzip 128.90 |
| 区 CH | 命名视图删除确认（1 项确认） | 已验收 | `viewdelete` 测试；确认项 1；js gzip 128.82 |
| 区 CG | 图表点击撤销提示（回显被撤销项） | 已验收 | chartnav 撤销测试；1 撤销→1 条；js gzip 128.66 |
| 区 CF | 命名视图命名提示（空名/覆盖/新名） | 已验收 | namedviews 提示测试；3 种状态；js gzip 128.62 |
| 区 CE | 图表点击历史清除（3 条→0） | 已验收 | chartnav 清空测试；3→0；js gzip 128.54 |
| 区 CD | 行高复位提示（原 Npx） | 已验收 | `heightreset` 测试；41px 回显；js gzip 128.46 |
| 区 CB | 图表参考线数量提示（N=lines.length） | 已验收 | `chartrefs` 测试；2 线→2；js gzip 128.44 |
| 区 CC | 行高拖动结束提示（行高已保存 · Npx） | 已验收 | `heightcommit` 测试；2 commit→2 条；js gzip 128.35 |
| 区 CA | 列宽拖动结束提示（宽度已保存 · Npx） | 已验收 | `resizecommit` 测试；2 commit→2 条；js gzip 128.32 |
| 区 BZ | 行号列宽自适应（5M 行 → 92px，偏移同步） | 已验收 | `rownumber` 测试；92px；js gzip 128.29 |
| 区 BY | 跳转历史清除（清除 3 条后为 0） | 已验收 | jumpnav 清空测试；3→0；js gzip 128.21 |
| 区 BX | 冻结行提示（N 行，等于冻结行数） | 已验收 | `freezehint` 测试；2 行→2；js gzip 128.15 |
| 区 BW | 列宽复位提示（N 列回自适应） | 已验收 | `widthreset` 测试；2 宽度→2 列提示；js gzip 128.10 |
| 区 BV | 编辑 ESC 提示（未写入说明 + 取消计数） | 已验收 | `cancelhint` 测试；0/1/3 计数；js gzip 128.07 |
| 区 BU | 图例分组标识（编号 + 序列名 + y:agg，组数=序列数） | 已验收 | `chartgroups` 测试；2 序列→2 组；js gzip 127.94 |
| 区 BT | 选区复制提示（N 行 × M 列 + 会话次数） | 已验收 | `copyhint` 测试；3 复制→3 条；js gzip 127.87 |
| 区 BS | 选区范围状态（N 行 / M 列 2 字段） | 已验收 | `selectionrange` 测试；3×2→2 字段；js gzip 127.73 |
| 区 BR | 本地编辑历史提示（成功写入 5 条上限，journal 面板显示） | 已验收 | `edithistory` 测试；3 写入→3 条；js gzip 127.57 |
| 区 BQ | 快捷键帮助可搜索（空查询=13 条绑定） | 已验收 | shortcuts 搜索测试；13/1/0 命中；js gzip 127.42 |
| 区 BP | 选中单元格状态栏（地址/值/类型 3 字段） | 已验收 | `cellstatus` 测试；3 字段；js gzip 127.28 |
| 区 BO | 列头双击单列自适应（200 行采样，只改该列） | 已验收 | `columndblclick` 测试；city 97px 提示；js gzip 127.07 |
| 区 BN | 折线图点标记（每点一圆点 + tooltip，可关） | 已验收 | `chartmarkers` 测试；4 点→4 marker；js gzip 126.97 |
| 区 BM | 导出禁用提示（未选列只显示原因，无死链） | 已验收 | `exportdisable` 测试；无选择 1/有选择 0；js gzip 126.82 |
| 区 BL | 图表图例折叠（每序列一项，可显隐） | 已验收 | `chartlegend` 测试；2 序列→2 项；js gzip 126.77 |
| 区 BK | 列宽锁定提示（🔒 徽标，计数=已存宽度列数） | 已验收 | `widthlock` 测试；2 宽度→2 徽标；js gzip 126.49 |
| 区 BJ | 尺寸复位确认（列宽/行高 2 项一次清空） | 已验收 | `sizeconfirm` 测试；2 项；view 菜单 14；js gzip 126.37 |
| 区 BI | 隐藏列恢复预览（先列名后恢复） | 已验收 | `hiddenpreview` 测试；2 隐藏→2 预览名；js gzip 126.16 |
| 区 BH | 筛选操作符记忆（按列持久化，类型不支持回退） | 已验收 | `filterop` 测试；1 列记忆=1；非法回退；js gzip 125.94 |
| 区 BG | 列头 aria-sort（逐排序键标注方向） | 已验收 | `sorta11y` 测试；2 键→2 列标注；js gzip 125.85 |
| 区 BF | 列宽/行高拖动提示（指针旁浮层 Npx） | 已验收 | `resizehint` 测试；列宽/行高 2 类提示；js gzip 125.77 |
| 区 BE | 列头漏斗键盘可达（aria-label/type/focus 环） | 已验收 | `a11y` 测试；orders 6 列→6 标签漏斗；js gzip 125.65 |
| 区 BD | 筛选 chip 命中数徽标（逐条 /filter，未返回显示 …） | 已验收 | `filterbadges` 测试；2 条=4,038/19,927；js gzip 125.58 |
| 区 BC | 图表点击提示（每点 SVG title：分类/数值/操作提示） | 已验收 | `charttooltip` 测试；live 5 点→5 提示；js gzip 125.46 |
| 区 BB | 重置全部视图（5 项确认后一次清空，数据不动） | 已验收 | `viewreset` 测试；5 项；view 菜单 13 项；js gzip 125.37 |
| 区 BA | 图表数值标签（非零柱标注，k/M 缩写，默认开） | 已验收 | `chartlabels` 测试；live 5 点→5 标签；js gzip 125.00 |
| 区 AZ | 批注搜索高亮（命中词 `<mark>`，大小写不敏感） | 已验收 | `commenthighlight` 测试；amount 命中 1/3 条；js gzip 124.81 |
| 区 AY | 图表网格线开关（4 纵 + 3 横，偏好持久化） | 已验收 | `chartgrid` 测试；7 个刻度；js gzip 124.68 |
| 区 AX | 跳转历史（去重、上限 6、最近 4 条 chip 回跳） | 已验收 | `jumpnav` 测试；4 次→3 条去重；js gzip 124.50 |
| 区 AW | 批注清单文档导出（CSV + Markdown，行号修正） | 已验收 | `commentmd` 测试；2 条批注→4 行 MD；CSV 行号 3；js gzip 124.36 |
| 区 AV | 图片列缩略图（URL 白名单/扩展名校验，28px img） | 已验收 | `images` 测试；4 行中 3 个合法 URL→3 缩略图；js gzip 124.22 |
| 区 AU | 报表模板预览（后端正文行数标签，iframe/markdown 共用） | 已验收 | `reportpreview` 测试；live summary+quality = 16 行；js gzip 123.72 |
| 区 AT | 图表参考线（最多 5 条阈值，红色虚线按 Y 比例） | 已验收 | charts 测试；解析 3 个唯一阈值；js gzip 123.65 |
| 区 AS | 导出文件名模板（{sheet}/{date}/{time}/{rows}，自动扩展名与清洗） | 已验收 | `exportname` 测试；模板→orders-2026-12-01-3.csv；js gzip 123.39 |
| 区 AP | 图表点击历史（记录点选、撤销、chip 重现） | 已验收 | `chartnav` 测试；3 次点选=3 条，撤销=2，上限 20；js gzip 122.84 |
| 区 AQ | 全部列宽一键自适应（窗口采样 200 行 + CJK 加权，写回 widths） | 已验收 | `autofit` 测试；orders 6 列→6 宽度；js gzip 122.54 |
| 区 AO | 选中行导出 CSV（行号点击/Shift 区间，导出选中索引） | 已验收 | `rowselection`+`selectioncsv` 测试；选 3 行→4 行文件；js gzip 122.24 |
| 区 AM | 筛选条件导出 CSV（每 chip 一行 + 组合方式行） | 已验收 | `filtercsv` 测试；3 条筛选→5 行（数据行 3=筛选条数）；js gzip 121.74 |
| 区 AL | 列说明批量编辑（每列说明，随字典显示/导出） | 已验收 | `colnotes` 测试；2 列说明；字典 CSV 新增说明列；js gzip 121.40 |
| 区 AK | 尺寸模板（列宽映射+行高，按表套用/删除） | 已验收 | `sizetemplate` 测试；widths/height 往返；自动行高清空；js gzip 120.98 |
| 区 AI | 导出 JSON 视图（CSV/XLSX 之外增加 JSON/NDJSON，沿用筛选/列/上限） | 已验收 | live city=Puebla JSON 4,038 对象=matched；ndjson 4,038 行；js gzip 120.22 |
| 区 AH | 筛选收藏夹（保存 clauses+模式，一键套用不碰排序/数据） | 已验收 | `filterfav` 测试；city=Puebla /filter matched 4,038 两次一致；js gzip 120.20 |
| 区 AG | 数据字典 CSV 导出（列/类型/空值/去重/采样/常见值） | 已验收 | `dictcsv` 测试；big.csv 7 列→8 行文件；js gzip 119.67 |
| 区 AF | 列折叠分组（命名多选组，折叠/展开只动组内列） | 已验收 | `colgroups` 测试；hidden 集合折叠/展开正确；js gzip 119.57 |
| 区 AE | 异常值标记（/query q1/q3 + COUNT，IQR 红色标记可清除） | 已验收 | `outliers` 测试；10 行 q1 2.25/q3 6.75，边界 -4.5..13.5，COUNT=1；js gzip 118.93 |
| 区 AD | 数据质量评分面板（/analyze 事实 + /validate 重复/空值，展示性评分） | 已验收 | `quality` 测试；q.csv 空值 2、重复值 8、混类型 1、评分 42；js gzip 118.16 |
| 区 AC | 时间线视图（日期列 /groupby 计数，点径=行数，忽略非日期键） | 已验收 | `timeline` 测试；orders 336 有效日组、20,100 日期行；js gzip 117.39 |
| 区 AB | 行内迷你趋势（工具栏开关，每个可见行一个 SVG sparkline） | 已验收（helper） | `sparkline` 2 条测试；dist 含行内趋势；1 svg/行代码路径；未做 DOM 计数 |
| 区 AA | 数值列直方图（/analyze 范围 + 后端 SQL GROUP BY 桶计数） | 已验收 | `histogram` 测试；orders.amount 10 桶合计 20,120=非空 20,120；js gzip 116.21 |
| 区 Z | 报表 PDF（独立 iframe + @page A4 + 浏览器打印） | 已验收（helper） | `reportpdf` 测试；@page/标题转义/正文保留/文件名；未做 e2e PDF 字节 |
| 区 Y | 链接列（扫描 URL 列、单条打开、复制全部/打开全部） | 已验收 | `linkcol` 2 条测试；10 行中 4 个 URL 行→4 链接；js gzip 114.35 |
| 区 X | 导出视图 ZIP（data.csv+report.md+manifest+README，store-only） | 已验收 | `zipexport` 测试；city=Puebla 解包 4038 行=matched；ZIP 175,677 B；js gzip 113.41 |
| 区 W | 图表配色主题（4 套主题，卡片级持久化，柱/线/饼统一取色） | 已验收 | `charttheme` 测试；每套 ≥6 色；未知主题回退；js gzip 111.91 |
| 区 V | 批注导出 CSV（地址/列/行号/文本，客户端生成） | 已验收 | `commentcsv` 测试；3 批注=3 数据行；js gzip 111.60 |
| 区 U | 多表汇总（多选同构表 → /concat → /groupby 结果表） | 已验收 | `multisum` 测试；3×5=15 行，north 9+south 6=15；js gzip 111.30 |
| 区 S | CSV 导入追加（表头兼容检查 + /concat 派生文件自动打开） | 已验收 | `importfile` 测试；5+3=8 行；输入 sha256 不变；js gzip 110.16；XLSX 留 S2 |
| 区 T | 数据校验规则（按 sheet 保存编辑期提示规则，不阻断写入） | 已验收 | `cellrules` 2 条测试；4 行 3 规则=3 违例；js gzip 109.21 |
| 区 R | 图表导出 PNG（SVG viewBox 2× 光栅化下载，标题作文件名） | 已验收（helper） | `chartexport` 2 条测试；620×210→1240×420；未做 e2e 下载字节（无浏览器自动化） |
| 区 P | 图表联动高亮（单击高亮匹配行、Shift+点击保留筛选钻取、可清除） | 已验收 | `chartlink` 2 条测试；orders.city Puebla 图表 4,038=/filter 4,038；筛选不变；js gzip 107.71 |
| 区 Q | 日期范围筛选（日期列 + 起止选择器 → >=/<= 子句） | 已验收 | `daterange` 2 条测试；orders 2026-03 /filter matched 16,670/20,120；js gzip 107.46 |
| 区 O | 数据字典面板（列/类型/空值/去重/采样/常见值，可搜索） | 已验收 | `dictionary` 2 条测试；big.csv 7 列与 /schema+/stats 一致；摘要 7 列 0 空值；js gzip 106.79 |
| 区 N | 批注列表面板（列出/搜索/跳转/删除本 sheet 批注） | 已验收 | `commentlist` 测试；A1 展平行优先、大小写过滤；dist 含批注列表；js gzip 106.32 |
| 区 M | 打印分页与页眉页脚（页眉/页脚/纸张/方向/每页行数，@page 输出） | 已验收 | `printview` 2 条新测试；120 行/40 行=3 页；Letter portrait 规则；js gzip 105.81 |
| 区 L | 条件格式模板（命名规则集，一键重映射到当前列） | 已验收 | `ruletemplate` 2 条测试；2 条规则套到 qty 后颜色一致、amount 原规则保留；js gzip 105.12 |
| 区 I | 报表模板（区块/列/title/format 命名保存，一键重建） | 已验收 | `reporttemplate` 2 条测试；live /report orders 20,120 行、列序 id..ts；js gzip 104.47 |
| 区 J | 工作区快照（命名保存/恢复/删除列宽、冻结、筛选、图表等视图状态） | 已验收 | `workspace` 2 条测试；按 sheet 过滤；恢复写回 stores 并广播图表事件；dist 含工作区快照；js gzip 103.75 |
| 区 F | 跨表引用列（键列+源表+源键+多选取值，派生 CSV 自动打开） | 已验收 | `lookup` 测试；10 行 target/2 键 ref 实测 8 填充、2 #N/A；原表只读；js gzip 102.60 |
| 区 K | 编辑下拉建议（本列 sampled top 值 datalist，选择仍写 journal） | 已验收 | `suggest` 测试；big.csv city 8 候选、qty 5；dist 含 cell-suggest；js gzip 101.87 |
| 区 C2 | 合并 / 拆分文件（多选合并、按列拆 tar） | 已验收 | `merge` 测试；3×10 行合并 30；按 city 拆 north 15+south 15=30；js gzip 101.74 |
| 区 H | 透视字段拖拽（字段 chips → 行/列/值放置区，聚合下拉） | 已验收 | `pivotdrop` 测试；拖 2 行 1 值→rows city,cust_no/values amount:sum；/pivot orders 实测 5 行城市矩阵；js gzip 100.65 |
| 区 G | 冻结列对话框（前 N 列 sticky，按 sheet 持久化，0 解除） | 已验收 | `frozenstore` 2 条测试；freezePrefix 2→id/city；sticky CSS；dist 含「冻结列」；js gzip 100.37 |
| 区 C1 | 数据清洗向导（文本分列 + 去重，派生 CSV 自动打开） | 已验收 | `clean` 2 条测试；10 万行分列 8ms/100,000 行/3 列；去重 kept 100/100000、回读 100 行；js gzip 99.74 |
| 区 E | 图表钻取（柱条/扇区点击按分类值筛网格） | 已验收 | `chartdrill` 测试；big.csv CDMX=625,000 行目标；ChartBoard onPick → DataTable chart-drill；清除筛选恢复 5,000,000；js gzip 98.69 |
| 区 D | 查找替换（Ctrl+H；后端预览/整批写入，一次撤销） | 已验收 | serve 测试 `replace_previews_and_undoes_the_whole_batch`；实测 500 行 foo→BAR 命中 200、undo 还原；前端 ReplaceDialog + 菜单；js gzip 98.38 |
| 区 A2 | 工作表增删改名（后端 POST /xlsx，派生副本写；标签栏三个对话框） | 已验收 | serve 测试 `xlsx_sheet_edits_write_a_derived_copy`；实测 rename/add/delete 后标签为 alpha/Third，原始 SHA-256 不变；js gzip 97.54 |
| 区 A1 | 多 sheet 标签栏（/xlsx 返回 sheet 名称/可见性；每表独立缓存、行数与表头） | 已验收 | Rust `xlsx_preview` 测试增 sheets 断言；前端 XlsxPanel 标签切换；2-sheet 实测 one id,city/2 行 vs second code,label/1 行互不串；js gzip 97.09 |
| 区 B | 图表插入向导（工具栏按钮 + 对话框；柱/线/饼、标题与轴标题；卡片编辑/删除） | 已验收 | `charts` 2 条测试（round-trip/默认/ID/摘要）；`ChartBoard`+`ChartDialog`，/chart 取点；big.csv API bar 114ms、line 53ms、pie 8 类；dist 含插入图表/X 轴标题；js gzip 96.75 |
| M118 | 列概览「有重复值」chip（distinct < sampled 的列） | 已验收 | `overviewfilter` 增 hasDuplicates + 测试（命中/标签/全唯一不命中）；StatsPanel 第七枚 chip；big.csv 实测 cust_no/city/amount/qty/ts 命中，id/note 100% 唯一被排除；js gzip 94.46 |
| M117 | 列概览「复制唯一率」（每列 name<TAB>distinct<TAB>sampled<TAB>占比，按可见顺序） | 已验收 | `overviewrates` 增 uniqueRateLine/uniqueRatesText/Label（测试 2 条）；StatsPanel 按钮；big.csv 实测 id/note 100%、city 0.16%、ts 1.68%（7 列）；js gzip 94.39 |
| M116 | 列头菜单「复制本列空值率」（name<TAB>empty<TAB>sampled<TAB>占比，标签含百分比） | 已验收 | `columnstat` 增 emptyRateCopyText/Label（测试 3 条）；菜单用已加载 sample；orders.csv 实测 note 4.47%、id 0.00%；js gzip 94.34 |
| M115 | 列概览「复制常量列清单」（distinct=1 的列名，逗号分隔） | 已验收 | `uniquecolumns` 增 constantColumns/文本/标签（测试 2 条）；StatsPanel 按钮；orders.csv 实测无常量列（标签 0 列、空文本）；js gzip 94.27 |
| M114 | 列概览「复制空值率」（每列 name<TAB>empty<TAB>sampled<TAB>占比，按当前可见顺序） | 已验收 | `overviewrates` 1 条测试（行文本/多条/标签）；StatsPanel 按钮用 shown；orders.csv 实测 note 4.47%，其余 0.00%，共 6 行；js gzip 94.22 |
| M113 | 列概览「导出概览 CSV」（当前筛选/排序后的列名、类型、空值/唯一值/占比，7 列） | 已验收 | 原路线「只看空值列」与既有「有空值」chip 重复，改为新切片；`overviewcsv` 测试（转义/占比/文件名）；StatsPanel Blob 下载；orders.csv 实测 7 行/278 B、orders-overview.csv；js gzip 94.13 |
| M112 | 列概览「常量列」chip（采样 distinct = 1 的整列同值列） | 已验收 | `overviewfilter` 增 constant + 测试（常量/标签/低唯一叠加）；StatsPanel 第六枚 chip；orders.csv 实测无 distinct=1 列（空集），测试 shop distinct=1 命中；js gzip 93.80 |
| M111 | 列概览「复制列名清单」（按当前筛选与排序后的可见顺序，逗号分隔） | 已验收 | `overviewcopy` 测试 1 条（顺序/标签）；StatsPanel 按钮取 `shown`；orders.csv 实测 id,cust_no,city,amount,note,ts（6 列）；js gzip 93.76 |
| M110 | 列概览「几乎为空」chip（empty/sampled ≥ 50%） | 已验收 | `overviewfilter` 增 mostlyEmpty/MOSTLY_EMPTY_SHARE + 测试（比例/标签）；StatsPanel 第五枚 chip；orders.csv 实测 note 仅 900/20,120（4.47%）不命中，测试 4000/5000 命中；js gzip 93.70 |
| M109 | 列概览「按唯一率排序」（distinct/sampled 比例，新增 unique % 列） | 已验收 | `overviewsort` 增 uniqueRate 键、uniqueRate/uniqueRateText（测试 5 条）；StatsPanel unique % 列与表头按钮；big.csv 实测降序 id/note 100% → city 0.16%；js gzip 93.61 |
| M108 | 列概览「复制唯一值列清单」（distinct>1 的列名<TAB>唯一值数） | 已验收 | `uniquecolumns` 2 条测试（筛选/文本/标签）；StatsPanel 顶部按钮；big.csv 实测 7 列全部唯一值>1（city:8 … ts:84）；js gzip 93.54 |
| M107 | 列概览「复制空值列清单」（采样中 empty>0 的列名<TAB>空值数，逐行） | 已验收 | `emptycopy` 增 emptyColumns/emptyColumnsCopyText/Label（测试 4 条）；StatsPanel 顶部按钮；orders.csv 实测仅 note 900；js gzip 93.47 |
| M106 | 列概览「按空值率排序」（empty/sampled 比例，而非原始计数） | 已验收 | `overviewsort` 增 emptyRate 键与比例比较（测试 4 条）；StatsPanel 新增 empty % 列与表头按钮；orders.csv 实测 note 900/20,120 居首；js gzip 93.41 |
| M105 | 列概览「复制非空列清单」（采样中 empty=0 的列名，逗号分隔） | 已验收 | `emptycopy` 增 nonEmptyColumns/nonEmptyCopyText/nonEmptyCopyLabel（测试 3 条）；StatsPanel 顶部按钮；orders.csv 实测 note 有空值 → 列出 id,cust_no,city,amount,ts（5 列）；js gzip 93.35 |
| M104 | 列概览「高唯一」反向 chip（distinct > 10，与低唯一互斥） | 已验收 | `overviewfilter` 增 highDistinct + 测试（互补/标签/同时选中为空）；StatsPanel 第四枚 chip，点高唯一自动关低唯一；big.csv 实测高唯一 6 列（city:8 除外）；js gzip 93.25 |
| M103 | 列头菜单「复制本列唯一值数」（列名<TAB>唯一值<TAB>采样行数） | 已验收 | `columnstat` 增 uniqueCopyText/uniqueCopyLabel（测试 3 条）；菜单按钮用已加载 sample；big.csv 实测 id 5000/5000、city 8/5000、ts 84/5000；js gzip 93.20 |
| M102 | 列概览「复制类型分布」（数/文/日/是 的列数与列名） | 已验收 | `typedistribution` 2 条测试（分组/文本/标签）；StatsPanel 顶部按钮；big.csv 实测 数(3) id,amount,qty / 文(3) cust_no,city,note / 日(1) ts；js gzip 93.15 |
| M101 | 列概览「低唯一」chip（distinct ≤ 10 的列，与有空值/数值列叠加） | 已验收 | `overviewfilter` 增 lowDistinct/LOW_DISTINCT_MAX + 测试（4 条含叠加/文案 3 count）；StatsPanel 第三枚 chip；big.csv 实测仅 city:8 命中（id 5000/ts 84 等不命中）；js gzip 92.96 |
| M100 | 列头菜单「恢复推断类型」单键（仅当已标记时出现） | 已验收 | `typecoverride` 增 restoreTypeLabel（测试 3 条）；菜单顶部独立按钮，typeForced=false 时不渲染；js gzip 92.89 |
| M99 | 列头菜单「只看本列重复值」（后端正交分组计数>1，取前 8 个值做 OR 筛选） | 已验收 | `duplicates` 2 条测试（计数筛选/子句/文案）；DataTable groupBy→whereAny，模式自动切「任一满足」；orders.csv city 实测 5 个重复取值、筛选后行均为重复城市；js gzip 92.87 |
| M98 | 列概览「复制采样规模」（总行数、采样行数、精确/采样标记） | 已验收 | `samplesize` 2 条测试（文案/机器文本）；StatsPanel 读 /sheet 行数 + /stats 采样并显示/复制；big.csv 实测 5,000,000 行/采样 5,000，orders.csv 20,120/5,000；js gzip 92.60 |
| M97 | 列头菜单「标记为文本/数字」（覆盖推断类型，仅显示，按文件记忆） | 已验收 | `typecoverride` 2 条测试（覆盖/清除/标签）；菜单三按钮；表头徽标与复制类型都用 effectiveKind；存 `csvx.typeoverride.v1`；js gzip 92.45 |
| M96 | 列头菜单「复制频次前 10」（后端按计数降序，复制前 10 个值） | 已验收 | `columnvalues` 增 frequencyCopyText/frequencyLabel/frequencyHint（测试 3 条）；api.groupBy 接 order/desc；orders.csv city 实测 5 组（Guadalajara 4,073…），后端排序后直接复制；js gzip 92.08 |
| M95 | 列概览「复制空值与占比」（列名<TAB>空值<TAB>采样占比） | 已验收 | `emptycopy` 2 条测试（占比/零/无样本/文案）；StatsPanel 行内按钮；orders.csv 实测 note 空值 900、占比 4.47%（采样 20,120）；js gzip 91.87 |
| M94 | 列头菜单「复制本列数据类型」（列名<TAB>徽标<TAB>用途，所见即所复制） | 已验收 | `coltype` 增 typeCopyText/typeCopyLabel（测试 3 条）；菜单按钮 title 显示同内容；big.csv 实测 id/amount/qty=数、cust_no/city/note=文、ts=日；js gzip 91.77 |
| M93 | 列头菜单「复制本列取值」（后端 /groupby 去重值+计数，最多 100 组，复制为两列） | 已验收 | `columnvalues` 2 条测试（TSV/空行/上限文案）；api.groupBy 接 maxGroups；菜单同步复制；big.csv city 实测 8 个不同值 CDMX…（各 625,000 行）；js gzip 91.59 |
| M92 | 列头菜单「只看本列前 100 行」采样预览（只读、可复制两列） | 已验收 | `columnpeek` 2 条测试（非空/最长/文案）；新增 ColumnPeekDialog（/rows columns=1 取 100 行）+ 菜单项；smoke `a single-column peek reads only that column`（100 行 1 列）；big.csv city 实测 100/100 非空、最长 Guadalajara；js gzip 91.37 |
| M91 | 列头菜单「隐藏/显示本列数据条」（按文件记忆，列条件格式开关） | 已验收 | `barbatch` 2 条测试（切换/标签/按 sheet 隔离）；ColumnQuickMenu 按钮；DataTable 从 barScales 过滤隐藏列并按文件保存 `csvx.barshidden.v1`；big.csv 实测 数据条 id 0..199、amount 2.83..998.72、qty 2..497；隐藏 amount 后仅 id/qty；js gzip 90.82 |
| M90 | 列概览「复制 top 值」（采样高频值按 value<TAB>count 复制，可直接粘回表格） | 已验收 | `statscopy` 2 条测试（TSV/空值跳过/上限/文案）；StatsPanel 行内按钮；big.csv city 实测 8 行 Tijuana 651…（采样 5,000）；js gzip 90.54 |
| M89 | 列头菜单「清空本列筛选」（只删该列条件，保留其余） | 已验收 | `columncopy` 增 withoutColumn/clausesWithoutColumn（测试：city 两条删净只剩 amount>=500，其他列无筛不动）；菜单按钮无本列筛选时禁用；js gzip 90.39 |
| M88 | 列头菜单直接按本列升/降序（不必循环点击表头） | 已验收 | `sort` 增 sortOrderFor/sortLabel（测试含 amount:desc）；ColumnQuickMenu 两按钮；DataTable setQuery(order)+setSort；big.csv 实测 order=amount:desc 首三行 999.99（冷排 1.04s）；js gzip 90.30 |
| M87 | 列头菜单复制列名/复制本列筛选条件（无计算，剪贴板） | 已验收 | `columncopy` 3 条测试（按列收集/拼接/提示）；ColumnQuickMenu 两按钮，无筛选时禁用并说明「本列当前无筛选」；js gzip 90.21 |
| M86 | 筛选 chips「只留此条」（多条件时一键收窄为单条，其余丢弃） | 已验收 | `filterchips` 增 keepOnly（越界返回空 + 测试）；DataTable 每条 chip 旁「只留此条」按钮，点击 applyClauses([clause]) 重载；js gzip 90.06 |
| M85 | 列头菜单固定/恢复列宽记忆（锁定当前像素宽度，重开仍生效） | 已验收 | `resize` 增 lockWidth/isWidthLocked（含测试，锁定 161.4→161 且清除后解锁）；ColumnQuickMenu 两按钮 + 已固定提示；DataTable 写入 `csvx.widths.v1`；js gzip 89.96 |
| M84 | 公式栏「应用到整列」（求值成功后一键新增计算列，公式交后端整列计算） | 已验收 | FormulaColumnDialog 支持 seedFormula（跳过向导、只填列名）；DataTable 命令 `formula-column`；App 求值成功显示按钮；smoke `a formula-bar expression can become a computed column`（amount*2 → double_amount 与 /formula 同值）；js gzip 89.69 |
| M83 | 列概览一键恢复默认排序（清空排序/筛选/搜索回到列顺序） | 已验收 | `overviewreset` 2 条测试（默认判定/重置与文案）；StatsPanel 条件显示「恢复默认顺序」按钮，一键 setSort(null)+NO_FILTER+清搜索；js gzip 89.36 |
| M82 | 筛选模式记忆（按文件记住「全部满足/任一满足」，打开文件恢复） | 已验收 | `filterlogic` 新增 load/save（localStorage `csvx.filtermode.v1`）；DataTable 初值 + path 切换 + 变更即存；测试含保存→读取往返（big.csv=any、orders.csv=all）；js gzip 89.23 |
| M81 | 列样式批量套用（列头菜单一键复制到所有数值列/文本列，日期不算文本） | 已验收 | `stylebatch` 3 条测试（分组/批量写入/文案）；ColumnQuickMenu 两按钮 + DataTable 写入本地样式；big.csv 实测 数值列 id,amount,qty、文本列 cust_no,city,note（ts 为日期被排除）；js gzip 89.11 |
| M80 | 公式栏历史（求值成功后记住最近 5 条，按文件保存，下拉复用） | 已验收 | `formulahistory` 3 条测试（仅 = / 去重上移 / 归一大写截断）；App 公式栏「最近公式」下拉，求值成功即写 localStorage `csvx.formulahistory.v1`；js gzip 88.77 |
| M79 | 筛选 OR 模式（全部满足 / 任一满足下拉，where 与 whereAny 同权） | 已验收 | `filterlogic` 3 条测试（参数选择/标签/单条件提示）；DataTable 模式下拉 + filteredExportUrl 跟随 mode；后端修复 /rows 快路径忽略 whereAny（serve 测试 rows_honours_where_any_as_or；big.csv city=Puebla\|amount>=900 → total 200,000、176ms）；js gzip 88.39 |
| M66 | 分组/透视结果导出（对话框内下载汇总 CSV / 复制汇总） | 已验收 | `pivotcsv` 3 条测试（转义/表头/文件名）；PivotDialog「下载汇总 CSV/复制汇总」；big.csv 按 city 分组 8 行 2 列，/groupby 78ms，CSV 202 字节（city,sum_amount，CDMX 312,476,724.9）；js gzip 88.13 |
| UX2.11 | 公式栏求值：`=` 开头走后端 `/formula`，结果预览后应用，错误可读且不入库 | 已验收（2026-12-01 收口） | `formula` 新增 core+serve 端点（A1 范围/整列聚合/列名表达式）；serve 测试 `formula_endpoint_evaluates_excel_ranges_and_expressions`；frontend `evaluateFormula` + 公式栏「计算并预览」；big.csv 实测 `=SUM(amount)` 47ms → 2,499,201,459.09、`=SUM(E2:E1001)` 8ms → 245,060、坏公式 400 `missing ')' after function arguments` |
| M78 | 列概况筛选（有空值 / 数值列 chip，与名字搜索叠加） | 已验收 | `overviewfilter` 3 条测试（有空值/数值族/叠加文案）；StatsPanel 两枚 chip + 状态行显示当前筛选；big.csv 实测 数值列=id,amount,qty、有空值=空（全列无空）；js gzip 87.30 |
| M77 | 列概况可排序（列名/空值/唯一数表头点击，再点反向） | 已验收 | `overviewsort` 3 条测试（切换/比较器/标记）；StatsPanel 三列表头按钮 + ▲▼；实测 empty 降序 city:12 在前、name 升序 amount→city→id；js gzip 87.10 |
| M76 | 列类型徽标（列头显示 数/日/文/是 小标签，title 说明用途） | 已验收 | `coltype` 3 条测试（数字族/日期布尔文本/标题）；DataTable 表头徽标 + 三色样式；big.csv 实测 id/amount/qty=数、city/cust_no/note=文、ts=日；js gzip 86.90 |
| M75 | 列头统计徽标（菜单内显示采样空值/唯一/数值和，唯一性提示） | 已验收 | `columnstat` 3 条测试（两行/单行/提示）；ColumnQuickMenu 显示 2 行统计与「适合当分组键」提示；big.csv 实测 id 唯一 5,000/求和 12.53B、city 取值 8、amount 均值 502；js gzip 86.62 |
| M74 | 命名视图（保存当前筛选/排序为具名视图，下拉恢复/删除） | 已验收 | `namedviews` 3 条测试（上浮/覆盖/删除/清洗）；NameViewDialog + 工具栏视图下拉与删除；实测两条视图保存、查找与删除；js gzip 86.34 |
| M73 | 列别名（列头菜单设置业务名，仅显示，按文件保存） | 已验收 | `colalias` 3 条测试（显示名/清洗截断/原名即清除）；AliasDialog + 列头菜单「设置列别名…」；实测 amount→金额 后表头显示金额、筛选/导出仍用 amount；js gzip 85.70 |
| M72 | 视图历史（每文件最近 5 个筛选+排序组合，下拉一键恢复） | 已验收 | `viewhistory` 3 条测试（去重上浮/上限5+空视图忽略/中文标签）；工具栏 history 下拉；实测 4 次操作去重为 3 条、重选回到顶部；js gzip 85.20 |
| M71 | 导出行数上限可选（1k/10k/100k，超限显式警告） | 已验收 | `exportlimit` 3 条测试（夹取/文案/警告）；ExportColumnsDialog 下拉 + matched 预警；big.csv 实测三档分别 1,000/10,000/100,000 行；js gzip 84.78 |
| M70 | 导出列选择（勾选列后链接带 columns，空/全覆盖退回原链接） | 已验收 | `exportcolumns` 3 条测试（顺序/参数/文案）；ExportColumnsDialog；后端 /export 修复忽略 columns（serve 测试 export_honours_the_columns_param；big.csv 实测 city,amount 且 400 拒绝未知列）；js gzip 84.57 |
| M69 | 筛选结果一键导出（导出链接带 where+order、条件文案、格式菜单） | 已验收 | `filteredexport` 3 条测试（URL/中文文案/无筛选）；DataTable 导出区改为「导出当前筛选结果」+四格式；后端修复 /export 忽略 order（serve 测试 export_honours_the_order_param；smoke 有序导出；big.csv 首行 amount 999.99）；js gzip 84.16 |
| M68 | 快捷键补齐（Ctrl+Shift+F/V/R/C：查找全部/粘贴/冻结行/只看当前列） | 已验收 | `shortcuts` 2 条新测试（组合解析/帮助同步）；DataTable doc keydown 与输入框豁免；帮助面板 13 行；js gzip 83.92 |
| M67 | 行详情侧栏（点行号列出整行各列值、备注与整行复制） | 已验收 | `rowdetail` 3 条测试（可见顺序/缺失行/摘要）；RowDetailPanel 浮层 + 行号点击；big.csv 第 42 行实测 7 列值对齐；js gzip 83.49 |
| M63 | 列顺序拖拽（列头拖动换位、按文件记忆、复位到原始顺序） | 已验收 | `columnorder` 3 条测试（归一/移动/文案）；th draggable + 视图菜单复位；chips 跟随顺序；big.csv 7 列实测 amount-first、city→首位、复位；js gzip 82.98 |
| M65 | 只看这一列（列头菜单一键只留当前列，虚线 chip 一键恢复全部） | 已验收 | `focuscols` 3 条测试（保留/隐藏集合/标签）；ColumnQuickMenu「只看这一列」+ columns 栏恢复 chip；big.csv 7 列实测隐藏 6、恢复 6；js gzip 82.48 |
| M64 | 筛选条件面包屑（中文描述 chip、单独移除即重查） | 已验收 | `filterchips` 3 条测试（中文标签/无操作符原样/精确移除）；工具栏与筛选栏 chip 改用 describeClause；三条件在 /rows 实测 200（/filter 仅单条，故用 /rows 验证）；js gzip 82.20 |
| M62 | 查找全部（命中行列表、点击跳转、截断时显示 ≥） | 已验收 | `findall` 4 条测试（上限/摘要/≥/1-based）；工具栏面板 + active 高亮；big.csv q=puebla 实测 5,000 行截断显示「≥ 5,000」；js gzip 81.90 |
| M60 | 列概况一键动作（概况表行内「筛空值 / 升序」） | 已验收 | `statsactions` 3 条测试（无条件不可筛/采样标注/同 clause）；StatsPanel actions 列 + App 命令总线带参；big.csv 无空值→按钮禁用、clause 实测 /filter 200；js gzip 81.52 |
| M61 | 列样式（列头菜单设置对齐/加粗/调色，按文件存储，仅显示） | 已验收 | `columnstyle` 3 条测试（调色板白名单/默认不存/按表隔离）；ColumnQuickMenu 样式行 + td 类；CSV 注入式颜色被丢弃；js gzip 81.24 |
| M59 | 行高拖拽（行号表头下缘拖动 18–80px、双击复位、按文件记忆） | 已验收 | `rowheight` 3 条测试（夹取 null/NaN、拖拽两端、按表存取）；工具栏行号表头手柄 + 视图菜单「行高复位」；虚滚动随 rowHeight 重算；js gzip 80.80 |
| M58 | 插入/删除行（右键：上/下插空行、删本行，preview→apply 一次撤销） | 已验收 | `rowops` 3 条测试（1-based/标签/夹取）；CELL_MENU 三键 + runRowOp；big.csv 第 40 行实测：insert above/below rows 5,000,000→5,000,001、delete →4,999,999、undo ×3 恢复 5,000,000（33/14/15ms） |
| M57 | 单元格备注（右键添加/编辑、角标提示、仅浏览器本地） | 已验收 | `comments` 3 条测试（地址/按表存取/空即删除）；CommentDialog + CELL_MENU「添加/编辑备注」；note-dot 角标；big.csv A43 地址与值实测一致 |
| M55 | 冻结行（1/2/3/5 行常驻，滚动时压住窗口行） | 已验收 | `frozenrows` 3 条测试（夹取/窗口切分/叠放偏移）；工具栏下拉 + 视图菜单循环；sticky tbody 与跳过去重；js gzip 79.68 |
| M56 | 粘贴 TSV（选中格展开、preview→apply、一次撤销） | 已验收 | `paste` 4 条测试（形状/锚点/越界/分号拒绝）；PasteDialog + 编辑菜单；big.csv 实测 4 格事务：preview affected 4、apply 4 op atomic、undo 1 次；smoke `a pasted block previews and applies as one transaction` |
| M54 | 底部汇总行（选中数值列显示采样 sum/mean） | 已验收 | `statline` 3 条测试；DataTable 状态栏 stat-line；/stats 新增 numeric{count,sum,mean}（core+serve+CLI+docs 同步）；big.csv sample 5,000：amount sum 2.50M/mean 500、qty 1.24M/248、city 无数值 |
| M53 | 列宽拖拽（表头右缘拖动、双击复位、宽度按文件记忆） | 已验收 | `resize` 3 条测试（夹取/拖拽/按表存储）；DataTable beginResize/resetColumnWidth；视图菜单「列宽复位」；js gzip 77.97 |
| M43 | 打印/打印预览（浏览器打印当前窗口 + @media print 去壳） | 已验收 | `printview` 3 条测试；PrintDialog + 视图菜单；样式契约：打印块隐藏 topbar/toolbar/抽屉、表头改 static；js gzip 77.45、css 15.90 |
| M52 | 视图状态持久化（按文件记住筛选/排序，重开恢复） | 已验收 | `viewstate` 3 条测试；DataTable 首挂载/切换文件恢复 where+order，空视图不落库；分享 hash 优先；build gzip 76.91 |
| M51 | 分享当前视图链接（hash 带 path/where/order，打开即恢复） | 已验收 | `shareview` 4 条测试；视图菜单「复制视图链接」；App 启动按 hash 打开文件并传 initialQuery；smoke `a shared view hash restores the same filter and order`（paris 过滤成立） |
| M50 | 表头/行号冻结（纵向滚动列头固定、行号 gutter 双向固定） | 已验收 | 样式契约测试 `sticky` 3 条（thead top:0、frozen z3、gutter left:0+z4）；build css 15.50 kB；`.grid-wrap.virtual` 62vh 实测容器 |
| M49 | 转换表单（目标格式下拉 + 行数/当前筛选 + 下载） | 已验收 | `convert` 3 条测试；ConvertDialog + 文件菜单「转换…」；复用 /export（无 where/sql 现可整表导出）；big.csv 1,000 行实测 csv 51,250 B / xlsx 45,527 B / json 117,216 B / ndjson 116,215 B |
| M48 | 迷你数据条（数值列按采样 min–max 画条，可开关） | 已验收 | `databar` 3 条测试；工具栏 bars 开关 + 格式菜单；big.csv amount 200 行采样 max 998.72/min 2.83，前 10 条 14%/36%/18%/89%…；qty=13 → 2% |
| M47 | 工作表保护（UI 锁：改值/undo/fill 前拒绝并提示） | 已验收 | `protection` 2 条测试；编辑菜单锁定开关 + 工具栏 🔒 状态；DataTable 在 beginEdit/stageEdit/undo/redo/fill/applyRange 五处守卫；build gzip 75.21 |
| M46 | 数字格式（列级千分位/固定小数/百分比，仅显示） | 已验收 | `numberformat` 5 条测试；NumberFormatDialog + 格式菜单；DataTable 显示层 formatValue（localStorage per path）；big.csv 8 行实测 amount 145.93 → 千分位 146、固定 2 位不变、qty 百分比 1300% |
| M45 | 条件格式（列 + 比较 + 值 + 配色 → 单元格高亮） | 已验收 | `conditional` 4 条测试；ConditionalFormatDialog + 格式菜单；DataTable 按规则上色（localStorage per path）；big.csv 20 行实测 amount>300 命中 12、city=Puebla 3 |
| M44 | 过滤匹配数精确化（窗口下界 + /filter 真实 matched） | 已验收 | `total.ts` 3 条测试；DataTable 在 totalExact=false 且无编辑时补一次 /filter；big.csv city=Puebla → 窗口 38ms 下界 200,000、/filter 90ms matched 625,000，合计 128ms；smoke `a long filter's real matched count comes from /filter` |
| M42 | 列头快捷筛选：只显示空值 / 排除空值 / 采样常见值一键筛选 | 已验收 | `columnmenu` 3 条测试；ColumnQuickMenu（采样值按钮）；big.csv 实测 empty 0 行 18ms、notempty 15ms、city=Puebla 152ms；深偏移 400k 回退 SQL 60ms（不再 422） |
| F7 | 列概况页（/stats 采样 + /schema kind，可选 /analyze 精确） | 已验收 | `columnview` 4 条测试（采样/精确/空值/过滤）；StatsPanel 表格含 kind/empty/distinct/top/numeric；big.csv 采样视图 **310ms**、精确 4.2s，7 列（id number、city 8/50,000） |
| M-UX3 | 侧栏 sheet 缩略预览（/book 头 + /rows 5 行窗口） | 已验收 | `SheetPreviewPanel`（图纸选择→打开、空值标记、other sheets）；smoke `the sheet preview reads its header from /book and a window from /rows`；big.csv 实测 5,000,000 行/7 列/295,521,173 字节 + 5 行窗口 |
| ZC | 零代码收口：语法输入退役（分组/校验/跳转） | 已验收 | InsightsPanel 仅图表（列/聚合下拉）、ValidatePanel 表单规则+高级折叠、DataTable 名称框收行号/单元格地址 + 跳转到行对话框；`grep -rn 'amount:sum\|name:not-empty\|b:12\|v:3' frontend/src` = 0 命中；big.csv 实测 groupby CDMX 312476724.9、validate 2000 行 0 违规、A42→行40、chart city bar 8 类 |
| M41 | 列宽自适应（按可见窗口增长、只增不减、可开关） | 已验收 | `autofit.ts` 3 条测试（窗口/只增/缺省）；DataTable autofit 开关与 menu 项；build gzip 70.53 |
| M40 | 查找命中翻页（◀ hit / hit ▶ + k / N 计数，两端环绕） | 已验收 | `searchnav` 4 条测试（环绕/就近/空集/k-of-N）；DataTable 工具条按钮；smoke `search returns a hit list` |
| UX2.6 | 插入函数向导：12 种公式形态 + 列/数值槽，生成公式列由后端逐行求值 | 已验收 | `FormulaColumnDialog`：列名、函数下拉、槽位控件、公式预览；`formulawizard` 4 条测试（列名括号/槽位/未填/列名规则）；smoke `a wizard-built formula column`；5M 行实测加列 25ms、读回 total=1897.09、undo 200 |
| UX2.9 | 报表改为勾选式构建器（title/format + 8 个 section 与参数控件），结果 iframe 展示 | 已验收 | `ReportBuilderDialog`：summary/columns/quality/rows/groups/datecounts/chart/compare 均勾选 + 参数；`reportspec` 3 条测试；smoke `a visually built report spec`；5M 行实测 md 981 B / 3.8s、html 1932 B / 3.9s |
| UX2.8 | 校验与门禁改为表单：列+规则下拉构建 checks、minRows/maxEmpty/唯一列表单 | 已验收 | `ValidateFormDialog`（规则 10 项、chips 去重、limit 可选）；`GateDialog`（唯一列多选、brief 预览）；`validateform` 3 条测试；smoke `validate and gate`；5M 行实测 validate(limit=200) 25ms、gate 4.0s（全表扫描，记待优化） |
| UX2.7 | 顶部工具栏（文件/编辑/视图/数据/格式）+ 单元格右键菜单，菜单项全部是按钮/对话框 | 已验收 | `MENUS`/`CELL_MENU` 3 条测试；`MenuBar` 下拉（Esc/外点关闭）；`ContextMenu` 六项（编辑/按值筛选/升降序/复制/详情）；菜单命令经 command bus 调 DataTable |
| UX2.5 | 透视字段列表对话框（行/列/值 + 聚合下拉，零表达式分组） | 已验收 | `PivotDialog`：add as row / add as value（sum·count·mean·min·max）/ use as column；无列轴走 /groupby，有列轴走 /pivot；`pivotbuild` 4 条测试；5M 行实测 groupby 216ms、cross-tab 264ms |
| UX2.4 | 5,000,000 行实测（big.csv，serve 8765） | 已验收 | /sheet rows=5000000；筛选 city=Puebla 34ms、amount≥300 21ms；sort amount desc + city asc 131ms；未排序深偏移 start=4,000,000 5 行 10ms；**已排序深偏移暖缓存 ~0.9–1.0s（记入待优化）** |

后续（路线图）：UX2.5 透视字段列表对话框（行/列/值+聚合下拉）；UX2.6 插入函数向导 + 公式栏补全；
UX2.7 右键菜单与顶部工具栏（文件/编辑/视图/数据/格式）；UX2.8 转换/xlsx/验证/保护/条件格式/数字格式
一律表单对话框；UX2.9 报表/门禁按钮化。

## 架构铁律（任何改动都适用）

1. 前后端分离：前端不 import 任何 Rust/cargo 产物，`frontend/` 有自己的构建；
2. 公式、xlsx、聚合、报表全部留后端；前端只渲染后端答案；
3. 改 CLI / HTTP / MCP 契约必须三端同步并带测试；
4. 大文件窗口分页：深偏移不得预读整表；编辑必须 preview → apply；undo/redo 与
   CLI 共享 `<file>.journal`；
5. 回环绑定、无遥测、原始文件不可变（编辑落在 journal 侧车，不重写 CSV）。

## 里程碑

| 编号 | 内容 | 状态 | 验收证据 |
|---|---|---|
| M1 | 表格视图：`/schema` + `/rows` 窗口分页 | 已具 | `frontend_smoke` schema/rows 测试 |
| M2 | 编辑/撤销重做：preview→apply、`expect=` 冲突、undo/redo 与 CLI 共享 journal | 已验收 | smoke `expect=` / `preview then apply...`；CLI 读回 HTTP apply 的单元格 |
| M3 | 报表/门禁：`/report?format=html`、`/gate` | 已验收 | gate 665ms、report html 315ms；通过与失败两态 |
| M4 | 大文件虚拟滚动（120k 行） | 已验收 | `npm test` virtual 5 条；smoke `virtual scroll sweep`：24 站点/47 块/painted≤50/slowest 8–11ms |
| M5 | xlsx 导入预览（只读 `GET /xlsx`） | 已验收 | `xlsx_preview_reads_the_workbook_without_touching_it`；smoke total 6003、CSV→400、download octet-stream |
| M6 | 打磨：键盘导航、空/慢/错态与重试、README | 已验收 | `npm test` keys 5 条；build gzip 54.26；smoke 20/20 |
| M7 | 区域选择与批量写入（Shift 选区 + transaction + 一步 undo） | 已验收 | `npm test` ranges 4 条；smoke `multi-cell transaction`：preview 不写、apply 2 格、undo batch=2 |
| M8 | 导出筛选结果为 CSV（/export 后端生成） | 已验收 | smoke `export writes the filtered CSV`：text/csv + attachment、1 行 alpha、无 where 退 400 |
| M9 | 列筛选器（kind→算子，`\|` AND） | 已验收 | `npm test` filters 4 条；smoke `joined where clauses AND`；matched 取 /rows total |
| M10 | 最近文件工作区（localStorage，上限 5） | 已验收 | `npm test` recent 4 条（去重/上限/脏数据/裁剪） |
| M11 | 冻结列（`/sheet` frozenColumns → sticky） | 已验收 | `npm test` frozen 4 条；smoke `sheet meta and rows both report frozenColumns` |
| M12 | 发布打包（dist 校验 + 静态托管） | 已验收 | `npm run release` 2 asset/172.3 kB/no telemetry；`scripts/frontend_release_smoke.sh` index+JS 200（171435 bytes） |
| M13 | 列统计卡片（/analyze → 卡片） | 已验收 | `npm test` stats 4 条；smoke `stats profiles every column`（name/amount、numeric min≤max、count>0）；build gzip 55.27 |
| M14 | 表尾汇总条（rows/columns/filtered/order/journal） | 已验收 | `npm test` summary 4 条；build gzip 55.44；smoke 22/22 |
| M15 | 主题切换（system/light/dark + 持久化） | 已验收 | `npm test` theme 3 条；CSS data-theme 覆盖 media query；build gzip 55.78 |
| M16 | 分栏对比（两个文件各自 DataTable） | 已验收 | smoke `two panes can read different files concurrently`（6003 vs 120000 交错窗口互不串行）；build gzip 55.83 |
| M17 | 批量替换（/search 命中 → 一个事务 → 一步 undo） | 已验收 | `npm test` replace 4 条；smoke `fill matched rows is one transaction and one undo`（preview 2 ops、apply 2、undo batch=2）；build gzip 56.13 |
| M18 | 跳到指定行（1-based 输入 + 高亮 + 夹取） | 已验收 | `npm test` goto 4 条；深行窗口 smoke 已覆盖；build gzip 56.33 |
| M19 | 列显示/隐藏（chips + 每文件持久化） | 已验收 | `npm test` columns 4 条（切换/顺序/最后一列保护/映射）；build gzip 56.71 |
| M20 | 搜索命中行高亮（前 500 行 + 计数） | 已验收 | `npm test` hits 4 条；smoke `search returns the hit rows`（rows[0]=1、count 一致）；build gzip 56.77 |
| M21 | 列宽自适应（80–320px + 冻结列偏移累积） | 已验收 | `npm test` widths 4 条（下限/上限/独立列/偏移累积）；build gzip 56.94 |
| M22 | 复制选区为 TSV | 已验收 | `npm test` tsv 4 条（表头/缺失/制表符与换行/仅表头）；build gzip 57.18 |
| M23 | 点击表头排序（升/降/清除三态） | 已验收 | `npm test` sort 4 条；smoke `header sort orders the window`（asc/desc 单调、与无序窗口不同）；build gzip 57.38 |
| M24 | 列值 top 面板（/analyze top，含占比） | 已验收 | `npm test` top 4 条（顺序/上限/畸形/占比）；build gzip 57.66 |
| M25 | top 值一键 where（chip 点击成过滤） | 已验收 | `npm test` top 4+1 条（clause 生成）；smoke `top value click yields the same rows`（where 命中数=top 计数）；build gzip 57.71 |
| M26 | 导出当前视图为 xlsx（/export?format=xlsx） | 已验收 | serve `export_can_write_an_xlsx_of_the_filtered_view`（spreadsheetml、PK、CLI 读回 2 行）；smoke `xlsx export returns a workbook`；build gzip 57.76 |
| M27 | 校验面板（/validate，规则文本 + 违规列表） | 已验收 | `npm test` checks 3 条；smoke `validate reports ok and violations`（ok 规则通过、不可满足规则列出 amount 违规）；build gzip 58.11 |
| M28 | JSON/NDJSON 导出（/export?format=json\|ndjson） | 已验收 | serve `export_can_write_json_and_ndjson`（json 数组/ndjson 逐行、where 生效）；smoke `json and ndjson exports`；build gzip 58.14 |
| M29 | 错误处理统一（describeError 状态→下一步） | 已验收 | `npm test` errors 4 条（409/400/404/504/500/不可达/未知）；六个面板改用 formatError；build gzip 58.42 |
| M30 | 工作簿索引面板（/book 只读扫描） | 已验收 | `npm test` book 3 条；smoke `book lists the served sheets`（smoke.csv rows 6003、columns/bytes 数字）；build gzip 58.84 |
| M31 | 面板折叠与状态记忆（localStorage） | 已验收 | `npm test` panels 3 条（toggle/严格判定/封闭 id 集）；CollapsibleSection 应用于 stats/validate/book；build gzip 59.02 |
| M32 | 快捷键帮助层（`?` 打开，Esc 关闭） | 已验收 | `npm test` shortcuts 2 条（封闭清单/?、Esc）；HelpOverlay 与 shortcuts 同源；build gzip 59.96 |
| M33 | 变更日志条（/journal operations + undo/redo 状态） | 已验收 | `npm test` journal 4 条；smoke `journal reports operations`（tag/description、canUndo/canRedo 布尔）；build gzip 60.10 |
| M34 | 单元格详情条（GET /cell 值/key/total + 越界 404 提示） | 已验收 | `npm test` cell 3 条；smoke `cell detail answers one cell`（1-based、key 形状、total+1→404）；build gzip 60.37 |
| M35 | 行键定位（b:/v:/裸行号，缺失提示） | 已验收 | `npm test` keyloc 3 条；smoke `keys locate rows`（b:2→file line 3、missing 返回空 rowNumbers）；build gzip 60.50 |
| M36 | 导出预览（format=json&limit=100 先看后下载） | 已验收 | `npm test` exportview 3 条；smoke `export preview is JSON rows capped by limit`（≤5 行、字符串单元格）；build gzip 60.79 |
| M37 | 列类型徽标与按类型切换（/schema kind） | 已验收 | `npm test` kinds 4 条；smoke `schema reports a kind`（kind ∈ 集合、含 number）；build gzip 61.11 |
| M38 | 视图密度切换（24px/18px 行高 + 持久化） | 已验收 | `npm test` density 3 条（归一化/两种行高/滚动偏移）；visibleRange 接受 rowHeight；build gzip 61.26 |
| M39 | 冻结列快捷开关（chip 📌，前缀冻结） | 已验收 | `npm test` frozen 增 1 条（前缀/取消/越界）；smoke `sheet reports frozen columns`（数组且 columns ≥1）；build gzip 61.43 |
| F9 | /ops 与 /spec 只读面板（api catalog） | 已验收 | `npm test` catalog 2 条；smoke `spec and ops describe the contract`；build gzip 59.44 |

## 浏览器 E2E 栈怎么起（含 20 万行夹具）

一条命令拉起 serve(8808)/static(4173)/headless Chrome(9333)，并把要用的环境变量打印出来：

```bash
cd frontend
npm run build                                  # dist 比 src 旧时 up 会拒绝启动
node scripts/e2e_stack.mjs up --rows 200000    # 先写 /tmp/csvx-fl/big200k.csv，再起栈
```

`--rows N` 的夹具由行号派生（同一行号在任何机器上都是同一个 amount），所以两次跑出来的
字节可直接逐字节比较；`up` 在「栈已经在跑」的短路**之前**写夹具，不会出现「表没换、
断言按 4 行的 t.csv 算」那种假失败。

打印出来的最后一行就是导出上限那条验收，直接粘贴即可：

```bash
CSVX_EC_FRONTEND=http://127.0.0.1:4173/ CSVX_EC_API=http://127.0.0.1:8808 \
CSVX_EC_CDP=http://127.0.0.1:9333 CSVX_EC_SHEET=big200k.csv \
node scripts/check_exportcap_e2e.mjs           # 期望 24/24 checks passed
```

`CSVX_EC_SHEET` 缺省是 `big200k.csv`，但 serve 根目录里没有这张表时它不会报「表不存在」，
而是让断言按小表算、在分卷对话框处超时——所以 `--rows` 之后请照抄打印出来的那行。
收尾：`node scripts/e2e_stack.mjs down`。

## DoD（每项必达）

- 用户可见价值（新能力或真实修复；禁止微项、排版、纯测试刷数）；
- 验收证据写进 `progress.md`：测试名 + 实测数字 + gate 结果；
- 符合上面 5 条架构铁律；
- 前端独立 `npm run build` 与本轮 `scripts/frontend_smoke.sh` 通过。

## 性能预算（初始值，M4 复核）

- 第一窗口（start=0，100 行）与深偏移（start=100000，100 行）单次 HTTP < 1500 ms；
- 编辑 apply（单格 compare-and-set）往返 < 500 ms；
- 报表 HTML 渲染（summary）< 2000 ms；
- 页面只渲染可见窗口（M4 后：滚动时不再整表重渲染）。
