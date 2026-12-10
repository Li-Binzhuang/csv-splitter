# csvx 夜间检查点（2026-12-10 19:03）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1802**：`serve` 默认 8787、前端默认 8765——页面说「连不上」而服务就在那儿, fix, accepted
  - 证据：验收：前端 `npm test` → **992/992 passed**（新增 `servedby.test.mjs` 3 条）；`cargo test -p csvx-cli --test serve web_root` → **1 passed**（断言页面含 `name="csvx-api"` 且地址等于实际绑定）；
  - 证据（待核）：实测：`serve --web frontend/dist` 的 `/` 含 **`csvx-api" content="http://127.0.0.1:8996"`**；同一份 `dist` 由静态站托管时**没有**这行（0 次匹配）
- **Round 1801**：陈旧 dist 的最便宜检查：**不启服务**，只读两份文件, ci, accepted
  - 证据：验收：`python3 scripts/check_web_assets.py --self-test` → **`web_assets_self_test=ok`**（3 条：缺 css / 齐全 / 无引用）；
- **Round 1800**：`release-check.sh` 开始验前端：正例绿、两个反例都红, ci, accepted
  - 证据：验收：`bash scripts/release-check.sh` → **`ok / serves the built frontend`** + **`ok 2 referenced asset(s) present and served`**、**整体 passed**；
  - 证据：验收：`cargo test -p csvx-cli --test cli a_reader_that_closes_early` → **1 passed**；`--test cli` **556 passed**；clippy 干净
  - 证据：验收：`cargo test -p csvx-cli --test serve` → **224 passed**；`--test docs` → **25 passed**；

证据计数：可核查 5 条 / 待核 1 条
证据趋势：当前 17%，上次 0% ↑，近 30 次最高 17%
跳过（最近 2 天）：ui-visual ×1（最近 2026-12-10 13:34，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O39
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `39a21d1d test(e2e): all 27 check scripts speak line-start FAIL, and the self-test says so`
- `97960e45 ci(release): the cheapest staleness check needs no server`
- `02665123 ci(release): the artifact check opens the page, and fails if it is not the app`
- `c6e1bac7 feat(release): the tarball carries the frontend, so an installed release shows the real app`
- `4e355aa9 fix(cli): csvx | head no longer panics with a broken pipe`
- `3893fbba feat(serve): find the built app next to the binary, and stop letting a closed pipe kill the server`
- `b8f36ecf feat(serve): --web serves the real app, because --open was opening a different one`
- `742b203f feat(serve): a terminal user gets the browser opened for them`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
