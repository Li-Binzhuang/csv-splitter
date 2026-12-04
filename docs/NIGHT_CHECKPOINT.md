# csvx 夜间检查点（2026-12-04 16:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1615**：重编自证 parts=49 快速拒绝 + 拒绝文案不再瞎猜, fix, accepted
  - 证据：测试：`tests/filteredexport.test.mjs` **5 passed**（新增 `a refusal says what the server said, not what the status usually means`）
  - 证据：三、**浏览器复核**（探针 `walk_216.mjs`）：分卷对话框显示「这张表需要 50 卷（每卷最多 100,000 行，共 5,000,000 行），每次下载一卷」，ZIP 按钮「打包成一个 ZIP 下载（50 卷）」；
  - 证据（待核）：验收：`cargo build -p csvx-cli` 后二进制 **Dec 4 16:24:16**（晚于 `e07c4a40` 的 14:30:33）；活服务实测（探针 `curl -w 'http=%{http_code} t=%{time_total}'`，5,000,000 行 `big.csv`）
- **Round 1614**：分卷对话框点名卷数, feat, accepted
  - 证据：验收：`npm test` **869 passed / 0 failed**；新增/改断言 `partsLead` 输出「需要 50 卷」「每卷最多 100,000 行」、`zipPackLabel(50)` = 「打包成一个 ZIP 下载（50 卷）」
  - 证据：（`frontend/tests/exportparts.test.mjs`）；上一轮的 `a_too_small_parts_is_refused_before_any_packing` 复跑 **1 passed**
  - 证据（待核）：一、**问题**：对话框写「5,000,000 行需要分 50 次，每次下载一卷」
- **Round 1613**：parts 不够时立刻说清要几卷, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve a_too_small_parts_is_refused_before_any_packing` 通过；活服务实测（5,000,000 行 `big.csv`）
  - 证据：`a_too_small_parts_is_refused_before_any_packing` 之外的活服务对照：`parts=49` → **422 / 0.033s**，文案「这张表有 5000000 行，每卷 100000 行，需要 **50** 卷；parts 给的是 49」；`parts=50` → 200 / 8.848s / 69,488,229 B
  - 证据（待核）：三、**实测对比**（探针 `curl -w '%{time_total}'`）：5M 行 parts=49 —— 改前约 **13.5s** 才失败，改后 **0.033s**；同一张表 parts=50 正常出包 8.8s / 69.5 MB

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 56% ↓，近 30 次最高 56%
跳过：ui-visual ×2（最近 2026-12-03 20:45，CSVX_SKIP_VISUAL=1）；visual ×1（最近 2026-12-03 20:30，CSVX_SKIP_VISUAL=1）

## 未完成（结构不同的多项）

- [ ] 区 MM 分卷对话框的每卷行数
- [ ] 区 MN 前端卷数与后端卷数的一致性守卫
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
- [ ] 区 MK 字节来源提示只覆盖了表格导出区
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MD 巨型文件的滚动条够不到表尾
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：干净

## 最近提交

- `24354fc8 fix(export): show the server's reason instead of guessing it from the status code`
- `3cf000de docs(progress): note the concurrent-writer case that deferred the AOCI batch`
- `20e4bda7 feat(export): the parts dialog names the volume count the server will insist on`
- `e07c4a40 fix(export): refuse a too-small parts before packing, and name the real volume count`
- `b82a4c42 fix(export): an empty journal no longer makes a copy go through the engine`
- `21092cf7 feat(export): the notice says whether the file is the source bytes or a rebuild`
- `b08d8fca fix(export): a stale empty journal no longer retypes untouched cells`
- `5f7cf56f fix(checkpoint): keep the script path when splitting evidence sentences`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
