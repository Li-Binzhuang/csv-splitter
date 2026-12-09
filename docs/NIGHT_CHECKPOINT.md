# csvx 夜间检查点（2026-12-09 19:46）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1777**：`区 O29` 关闭：纯按钮对话框的初始焦点落到**主操作**，破坏性的留在「取消」, fix, accepted
  - 证据：验收：前端 `npm test` → **981/981 passed**（`helpfilter.test.mjs` 8 条，新增 5 条策略断言：输入框优先 / 主操作 / 无标注保持原样 / **禁用主操作不拿焦点** / 空对话框 -1）；
  - 证据：验收：前端 `npm test` → **980/980 passed**（`helpfilter.test.mjs` 7 条，新增「focus returns only when it should」）；
  - 证据：验收：前端 `npm test` → **979/979 passed**；`typecheck=ok`、构建通过；真机（数据 → 列说明 → Esc）实测
- **Round 1776**：`区 O28` 关闭：回位决策抽成具名函数，四条断言钉住, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1775**：`区 O27` 关闭：对话框关掉后键盘回到触发它的按钮——并且只在「焦点还在框内」时, fix, accepted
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

- `7b6a2d80 refactor(a11y): the restore decision is a named function with four cases`
- `b4c4eba8 feat(a11y): closing a dialog puts the keyboard back where it was`
- `3aa7fc0b feat(a11y): every dialog has a name, not just a role`
- `bc148f0a feat(a11y): every dialog says it is a dialog`
- `6ccd3005 feat(help): every keystroke is announced — 找到 4 条 / 没有匹配的条目`
- `d9efd210 feat(help): the panel holds focus, and only gives it back if it had it`
- `a7f2f829 feat(help): a paraphrase that matches nothing gets '也许你想找的是'`
- `37b61b56 fix(help): a search that matches nothing says so, and offers the way back`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
