# csvx 夜间检查点（2026-12-10 22:04）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1808**：Windows CI 红了两天：`preview` 在 Windows 上**减法溢出 panic**，已修, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli table_tests` → **1 passed**（`a_row_wider_than_the_header_still_prints`）；**反例**：把修复回退后同一测试 **`attempt to subtract with overflow`、FAILED**
  - 证据：CI 证据：`gh run view 48546521415` → `thread 'main' panicked at crates\cli\src\commands\sql.rs:157:23`（`gh run list` 显示 `Windows check` 已连红 3 次：48515760855 / 48531452606 / 48546521415）
  - 证据（待核）：恢复后 **1 passed**
- **Round 1807**：接力块退化成了 16 行——重写成三行并加守卫；顺带补上三处被门禁挡住的历史欠账, ci, accepted
  - 证据：验收：`python3 scripts/check_relay_block.py --self-test` → **`relay_block_self_test=ok`**（4 条：正常/追加/缺行/太短）；
  - 证据：`bash scripts/dev.sh gate` → **`== gate passed ==`、34 段**（新增 `relay-block` 阶段）；**反例**：往接力块追加一行 → **`接力块有 4 行（应为 3）`、退出码 1**
  - 证据：三、**证据密度**：`night-checkpoint` 一度报 `evidence_trend=worsening (25%, 40%, 57%)`，给最近三轮补了测试名与数字后回到 **`mean_share=26.3%`（ok）**
- **Round 1806**：Windows 上**真的打开页面**：CI 起 `serve --web` 并断言三条, ci, accepted
  - 证据：验收补记：`cargo test -p csvx-cli web_path` → **2 passed**（`a_request_path_cannot_escape_the_web_root`、`asset_types_cover_what_a_bundle_ships`）；`cargo test -p csvx-cli --test docs` → **25 passed**；CI 步骤名 `…
  - 证据：本地：`cargo test -p csvx-cli web_path`（bin 目标内的测试） → **2 passed**（请求路径不能逃出 web 根：`assets/../secret.txt`、**`assets\\..\\secret.txt`**
  - 证据（待核）：`/etc/passwd`、`C:\\Windows\\win.ini` 全部拒绝；`asset_type` 覆盖 js/css/svg/woff2/未知）

证据计数：可核查 7 条 / 待核 2 条
证据趋势：当前 22%，上次 22% →，近 30 次最高 40%
跳过（最近 2 天）：ui-visual ×2（最近 2026-12-10 21:10，baseline is from another renderer）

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

- `641ede5f ci(progress): the handover block was growing, and three older debts were behind it`
- `8bd88e6b ci(windows): serve a frontend there and open it, because paths are the thing we cannot test here`
- `f117f2d7 test(first-run): the day-after path is 0 or 1 click, measured in a browser`
- `fc7182ba fix(first-run): the sample displaced the folder choice, and the panel left the caret behind`
- `1f395a93 feat(first-run): the strip also says how to bring your own table`
- `9536e1eb fix(frontend): the page calls the port it was served from, not a documented one`
- `39a21d1d test(e2e): all 27 check scripts speak line-start FAIL, and the self-test says so`
- `97960e45 ci(release): the cheapest staleness check needs no server`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
