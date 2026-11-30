# 薄前端方案 / Thin Frontend Plan

状态：**已裁决（2026-11-30）**：用户选择「分离式独立框架前端」，不是内嵌薄前端。
实现落在 `frontend/`：自带 `package.json` + Vite/React/TypeScript 构建，只通过 HTTP
消费 `csvx serve`，不并入 cargo workspace。旧的「无 GUI / 不新建前端」约束就此解除。

## 现状

- `serve` 提供 opt-in viewer：`GET /`（`crates/cli/src/web/index.html`）；
- 发布包 smoke 验证 `GET /` 200，但未把它作为产品界面推广；
- 数据面已经齐全：`/ops`、`/rows`、`/edit`、`/report`、`/gate`、`/concat`、`/job`。

## 两条路

### A. 保持 API-only（当前）

- 不新增前端；
- 用户用 CLI/MCP/HTTP 或自己接前端；
- 目标里的「薄前端」按硬约束解释为**不做**；
- 零额外维护成本，符合「本地单用户、无 GUI」。

### B. 解禁 opt-in 网页薄前端

只做一个**由 `serve` 提供的本地网页**，不是桌面 GUI：

- 虚拟滚动表格（`/rows` 分页/窗口）；
- 单元格编辑走 preview → apply，撤销/重做走已有 journal；
- 报表页消费 `/report?format=html`，不重复渲染逻辑；
- 质量门禁页消费 `/gate`，显示 `passed/failures`；
- 不内嵌公式引擎、不做 xlsx、不做多用户；
- 所有状态仍在本地文件与 journal。

验收：

1. `GET /` 打开即可看到表；
2. 深偏移不阻塞（复用 `/rows` 的窗口/缓存）；
3. 编辑必须预览后 apply，失败不写；
4. 撤销/重做与 CLI 共享 journal；
5. 不新增网络依赖、登录或遥测。

## 建议

若「薄前端」确实是目标的一部分，选 **B**，但把「无 GUI」重新界定为
「不做桌面 GUI，允许 serve 自带的本地网页」。若不改约束，选 **A**，并在
`docs/ACCEPTANCE.md` 里把 S5 标为 intentionally out of scope。

## 决策

用户 2026-11-30 裁决：选 **分离式独立框架前端**（独立工程/构建，消费后端 HTTP API），
不走 `serve` 内嵌网页。后端保持稳定，只按需小修。

落地：

- `frontend/`（Vite + React + TS，独立 `npm run build`/`npm test`）；
- `scripts/frontend_smoke.sh` 起真实 `csvx serve`，用 Node 测试 `/schema`、`/rows`
  窗口、preview→apply、undo/redo，并验证 CLI 能读到前端 apply 的单元格；
- 后端不新增前端相关依赖，`crates/cli/src/web/index.html` 保持原样（opt-in viewer）。
