# csvx 夜间检查点（2026-12-04 14:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1613**：parts 不够时立刻说清要几卷, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve a_too_small_parts_is_refused_before_any_packing` 通过；活服务实测（5,000,000 行 `big.csv`）
  - 证据：`a_too_small_parts_is_refused_before_any_packing` 之外的活服务对照：`parts=49` → **422 / 0.033s**，文案「这张表有 5000000 行，每卷 100000 行，需要 **50** 卷；parts 给的是 49」；`parts=50` → 200 / 8.848s / 69,488,229 B
  - 证据（待核）：三、**实测对比**（探针 `curl -w '%{time_total}'`）：5M 行 parts=49 —— 改前约 **13.5s** 才失败，改后 **0.033s**；同一张表 parts=50 正常出包 8.8s / 69.5 MB
- **Round 1612**：导出提示条说清「这份文件是哪来的字节」, feat, accepted
  - 证据：验收：`npm test` **868 passed**（新增 `tests/exportbytes.test.mjs` **6 例**）、`frontend/scripts/check_types.sh` **typecheck=ok**
- **Round 1611**：task-11：陈旧空 journal 让导出把 182.90 改成 182.9, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve` **211 passed**（新增 `an_empty_journal_does_not_change_the_exported_bytes`）；
  - 证据：`an_empty_journal_does_not_change_the_exported_bytes` 覆盖此路径；5,000,000 行表上每卷少 11,927 字节是第三方实测
  - 证据：`scripts/dev.sh gate` 全量 **`== gate passed ==`**（26 段 **213.3s**，`ui-e2e ok`、`ui-visual ok`）

证据计数：可核查 6 条 / 待核 1 条
证据趋势：当前 14%，上次 29% ↓，近 30 次最高 44%
跳过：ui-visual ×2（最近 2026-12-03 20:45，CSVX_SKIP_VISUAL=1）；visual ×1（最近 2026-12-03 20:30，CSVX_SKIP_VISUAL=1）

## 未完成（结构不同的多项）

- [ ] 区 ML 分卷对话框的卷数预估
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
- 工作区：有未提交改动

## 最近提交

- `20e4bda7 feat(export): the parts dialog names the volume count the server will insist on`
- `e07c4a40 fix(export): refuse a too-small parts before packing, and name the real volume count`
- `b82a4c42 fix(export): an empty journal no longer makes a copy go through the engine`
- `21092cf7 feat(export): the notice says whether the file is the source bytes or a rebuild`
- `b08d8fca fix(export): a stale empty journal no longer retypes untouched cells`
- `5f7cf56f fix(checkpoint): keep the script path when splitting evidence sentences`
- `881f5beb feat(ci): refuse to read a trend out of a rewritten history`
- `957ea8ff feat(gate): judge the evidence trend, not just the latest number`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
