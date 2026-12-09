# csvx 夜间检查点（2026-12-09 13:17）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1702**：报告失败提示原样打印 JSON——与导出同一类问题，一起修）, fix, accepted
  - 证据：验收：前端 **926/926**（`reportpaths.test.mjs` 9 passed 新增「report failures read the JSON body」）、`typecheck=ok`；真机（`walk_317*.mjs`）
  - 证据（待核）：一、**根因**：`reportFailureText` 只映射 404/422，而「文件不在了」是 **400**；422 分支还把原始 JSON 拼进括号，并重复后端自带的 `error:` 前缀
- **Round 1701**：导出的失败路径：4xx 只认 422 → 现在都读；且两个分支都带「重试」, fix, accepted
  - 证据：验收：前端 **925/925**（`exportedges.test.mjs` 7 passed 新增「any refusal body is read, not just 422」）、`typecheck=ok`；真机（`walk_314*.mjs`）
- **Round 1700**：`区 MZ` 的一半：失败提示带「重试」，用同样参数再发一次, fix, accepted
  - 证据：验收：前端 **924/924**、`typecheck=ok`；真机（`walk_313*.mjs`）
  - 证据：验收：前端 **924/924**（`reportpaths.test.mjs` 8 passed 新增「the report budget follows the spec's real cost」）、`typecheck=ok`；
  - 证据：验收：前端 **923/923**（`ui-language.test.mjs` 6 passed，新增 `aggregate enums are rendered through their labels, not raw`）

证据计数：可核查 5 条 / 待核 1 条
证据趋势：当前 17%，上次 0% ↑，近 30 次最高 17%
跳过：ui-visual ×3（最近 2026-12-09 11:36，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NS 混合编码文件的乱码提醒
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**12**
- 工作区：有未提交改动

## 最近提交

- `10d9f416 fix(report): the failure text reads the JSON body instead of printing it`
- `1c00bcb6 docs: round 1701 — export refusals are read for any 4xx and offer 重试`
- `bd3b5bbc fix(ui): a refused export says why and offers 重试, for any 4xx`
- `eba35103 docs: round 1700 — a failed prewarm offers 重试 and the retry actually succeeds`
- `2d9b1a21 feat(ui): a failed job can be retried from the notice, with the same arguments`
- `8907e700 fix(report): the timeout follows the spec's measured cost, not a guess`
- `d87228d8 test(perf): 5M rows at 500k per volume measured — 34 MB zip in 4.9s, one volume in 0.10s`
- `b05bf52a test(ui): the link and image column dialogs walked`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
