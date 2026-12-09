# csvx 夜间检查点（2026-12-09 19:27）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1769**：`区 O20` 关闭：帮助面板的空结果有了人话和出口, fix, accepted
  - 证据：验收：前端 `npm test` → **974/974 passed**（新增 `helpempty.test.mjs` 2 条）；`typecheck=ok`、构建通过；
  - 证据：验收：前端 `npm test` → **972/972 passed**（`helpfilter.test.mjs` 5 条，新增性能守卫）；
  - 证据：验收：前端 `npm test` → **971/971 passed**（新增 `helpfilter.test.mjs` 4 条）；`typecheck=ok`、构建通过；
- **Round 1768**：`区 O19` 关闭：先量再做——匹配器实测 0.88 ms，不加后缀自动机, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1767**：`区 O16` 关闭：帮助面板四节共用一个匹配器；顺带修好「拉丁键匹配一切」, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 44%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×19（最近 2026-12-09 19:14，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O21 `matchesHelpQuery` 的**中文阈值 5** 是拍出来的
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `2a3f7967 test(help): the matcher has a budget, measured before changing algorithms`
- `c80ff78e refactor(help): one matcher for the four help sections, and the two traps it exposed`
- `9232e710 fix(help): a whole notice sentence now finds its explanation`
- `06232558 feat(ui): an error notice can hand its own sentence to the help panel`
- `d5cb23c3 feat(help): the help panel explains the refusals, generated from the translator itself`
- `f588c3e7 refactor(errors): rule ids are names now, so inserting a rule cannot shift the inventory`
- `48f5a70d refactor(errors): mapped refusals name the rule that handles them`
- `8e2d6f09 test(ui): the refusal inventory covers core too — 45 to 79 sentences — and the guard had a bug`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
