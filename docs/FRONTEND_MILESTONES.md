# 前端里程碑（M1–M6）与 DoD

PM/架构师 2026-11-30 定稿。前端是 `frontend/` 独立 npm 工程（React 18 + TypeScript +
Vite），只通过 HTTP 消费 `csvx serve`；后端是唯一事实源。

## 架构铁律（任何改动都适用）

1. 前后端分离：前端不 import 任何 Rust/cargo 产物，`frontend/` 有自己的构建；
2. 公式、xlsx、聚合、报表全部留后端；前端只渲染后端答案；
3. 改 CLI / HTTP / MCP 契约必须三端同步并带测试；
4. 大文件窗口分页：深偏移不得预读整表；编辑必须 preview → apply；undo/redo 与
   CLI 共享 `<file>.journal`；
5. 回环绑定、无遥测、原始文件不可变（编辑落在 journal 侧车，不重写 CSV）。

## 里程碑

| 编号 | 内容 | 状态 | 验收证据 |
|---|---|---|---|
| M1 | 表格视图：`/schema` + `/rows` 窗口分页 | 已具 | `convert_lists...` 系列 + `frontend_smoke` schema/rows 测试 |
| M2 | 编辑/撤销重做闭环：preview→apply、`expect=` 冲突、undo/redo 与 CLI 共享 journal | 已实现，待实测 | `expect=` 与 journal 测试、CLI 读回断言 |
| M3 | 报表/门禁面板：`/report?format=html`、`/gate` | 已实现，待实测 | `/gate` 通过与失败两态、`/report` text/html |
| M4 | 大文件虚拟滚动：十万行级流畅 | 已实现（本轮验收） | `npm test` 虚拟数学 5 条 + smoke `virtual scroll sweep`：24 站点、47 块、painted≤50、slowest 11ms |
| M5 | xlsx 导入预览 | 已实现（本轮验收） | 新增只读 `GET /xlsx` + `xlsx_preview_reads_the_workbook_without_touching_it`、smoke `xlsx preview is served by the backend importer`（total 6003、CSV→400、download octet-stream） |
| M6 | 打磨：键盘导航、空/慢/错误态与重试、README 快速上手 | 已实现（本轮验收） | `npm test` keys 5 条；空态/筛选无结果/retry 分支在 DataTable；build gzip 54.26；smoke 20/20 |
| M7 | 区域选择与批量写入（Shift 选区 + transaction + 一步 undo） | 已实现（本轮验收） | `npm test` ranges 4 条 + smoke `multi-cell transaction`：preview 不写、apply 2 格、undo batch=2 还原 |
| M8 | 导出当前筛选结果为 CSV（/export，后端生成） | 已实现（本轮验收） | smoke `export writes the filtered CSV`：text/csv + attachment、header `name,city,amount`、1 行 alpha、无 where 退 400 |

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
