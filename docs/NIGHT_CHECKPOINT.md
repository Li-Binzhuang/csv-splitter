# csvx 夜间检查点（2026-12-09 13:33）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1705**：全量 gate 通过；两处红都不是真回归, test, accepted
  - 证据：验收：`bash scripts/dev.sh gate` → **`== gate passed ==`**（27 段）；其中 `params=ok (41 个调用点)`、`parts_parity=ok rows=3 limit=2 needed=2`
  - 证据：一、**第一处红**：`every_documented_flag_exists` —— `progress.md` **开头第 26/27 行**（不是轮次记录里）写着 `npm --prefix frontend run …`
  - 证据：二、**第二处红**：`agent_api_honors_the_tool_allowlist` 报 `ConnectionReset`（os error 54）；**单独跑 1 passed** —— 是并发下的偶发
- **Round 1704**：打包失败提示也接上统一解析器；4xx 与 5xx 的分工写清, fix, accepted
  - 证据：验收：前端 **930/930**（`filteredexport.test.mjs` + `exportparts.test.mjs` 共 27 passed）、`typecheck=ok`
- **Round 1703**：抽出统一的「拒绝响应」解析器，替掉三份各丢一块的实现, fix, accepted
  - 证据：验收：前端 **930/930**（新增 `refusal.test.mjs` 4 passed，并接进 `npm test`——**守卫先抓到它没接线**）、`typecheck=ok`
  - 证据（待核）：一、**三份实现在同一件事上各错一处**：`exportRefusalText` 只认 422；`reportFailureText` 只映射 404/422 且**原样打印 JSON**；`zipFailureText` 先按状态码猜、再参考 body
  - 证据（待核）：三、**一个刻意的取舍**：后端 hint 常是**给终端看的英文**（`pass path=<…>`），翻译不了就**不显示**——把英文拼在中文句子后面像漏翻

证据计数：可核查 5 条 / 待核 2 条
证据趋势：当前 29%，上次 50% ↓，近 30 次最高 50%
跳过（最近 2 天）：ui-visual ×4（最近 2026-12-09 13:32，baseline is from another renderer）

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

- 未推送提交：**18**
- 工作区：有未提交改动

## 最近提交

- `88ecfac5 docs: round 1705 — gate green, and both red stages were noise or wording`
- `76c57d03 docs: round 1704 — the pack refusal path joins the shared parser`
- `16c47878 refactor(pack): the last hand-rolled refusal path uses the shared parser too`
- `23578140 docs: round 1703 — one refusal parser replaces three partial ones`
- `42e6aa44 refactor(errors): one parser for refusal bodies, because three copies each lost a piece`
- `8e9de21f docs: round 1702 — report failures parse their body instead of showing it`
- `10d9f416 fix(report): the failure text reads the JSON body instead of printing it`
- `1c00bcb6 docs: round 1701 — export refusals are read for any 4xx and offer 重试`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
