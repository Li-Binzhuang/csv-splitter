# csvx 夜间检查点（2026-12-10 18:30）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1801**：陈旧 dist 的最便宜检查：**不启服务**，只读两份文件, ci, accepted
  - 证据：验收：`python3 scripts/check_web_assets.py --self-test` → **`web_assets_self_test=ok`**（3 条：缺 css / 齐全 / 无引用）；
- **Round 1800**：`release-check.sh` 开始验前端：正例绿、两个反例都红, ci, accepted
  - 证据：验收：`bash scripts/release-check.sh` → **`ok / serves the built frontend`** + **`ok 2 referenced asset(s) present and served`**、**整体 passed**；
  - 证据：验收：`cargo test -p csvx-cli --test cli a_reader_that_closes_early` → **1 passed**；`--test cli` **556 passed**；clippy 干净
  - 证据：验收：`cargo test -p csvx-cli --test serve` → **224 passed**；`--test docs` → **25 passed**；
- **Round 1799**：发布包随带前端：装了 release 的用户也能看到**真界面**, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 4 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×1（最近 2026-12-10 13:34，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O38
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `02665123 ci(release): the artifact check opens the page, and fails if it is not the app`
- `c6e1bac7 feat(release): the tarball carries the frontend, so an installed release shows the real app`
- `4e355aa9 fix(cli): csvx | head no longer panics with a broken pipe`
- `3893fbba feat(serve): find the built app next to the binary, and stop letting a closed pipe kill the server`
- `b8f36ecf feat(serve): --web serves the real app, because --open was opening a different one`
- `742b203f feat(serve): a terminal user gets the browser opened for them`
- `9147d36d test(e2e): the three first-run buttons are clicked on every gate run`
- `02728ce7 fix(first-run): 统计某一列 was a button that did nothing`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
