# csvx 夜间检查点（2026-12-09 19:33）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1772**：`区 O24` 关闭：每次按键都有播报——屏幕阅读器知道搜到了几条, fix, accepted
  - 证据：验收：前端 `npm test` → **977/977 passed**（`helpempty.test.mjs` 4 条，新增「the count is announced, and says nothing when the box is empty」）；
  - 证据：验收：前端 `npm test` → **976/976 passed**（`helpfilter.test.mjs` 6 条，新增「the focus trap wraps at both ends」）；`typecheck=ok`、构建通过；
  - 证据：验收：前端 `npm test` → **975/975 passed**（`helpempty.test.mjs` 3 条）；真机（帮助，输入 `磁盘满了`）空态实测
- **Round 1771**：`区 O23` 关闭：帮助面板的键盘可用了——焦点进得去、留得住、还回来, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1770**：`区 O21` 关闭：**不降阈值**，改成空态给「也许你想找的是」——改写查询 top1 5/8, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：scroll-bench ×7（最近 2026-12-09 17:32，no median in the benchmark output）；ui-e2e ×1（最近 2026-12-09 15:46，frontend/node_modules is missing — run npm ci in frontend/ to cover the browser stage）；ui-visual ×19（最近 2026-12-09 19:14，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O22 「也许你想找的是」的**排序质量**
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `d9efd210 feat(help): the panel holds focus, and only gives it back if it had it`
- `a7f2f829 feat(help): a paraphrase that matches nothing gets '也许你想找的是'`
- `37b61b56 fix(help): a search that matches nothing says so, and offers the way back`
- `2a3f7967 test(help): the matcher has a budget, measured before changing algorithms`
- `c80ff78e refactor(help): one matcher for the four help sections, and the two traps it exposed`
- `9232e710 fix(help): a whole notice sentence now finds its explanation`
- `06232558 feat(ui): an error notice can hand its own sentence to the help panel`
- `d5cb23c3 feat(help): the help panel explains the refusals, generated from the translator itself`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
