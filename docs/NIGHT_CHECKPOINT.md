# csvx 夜间检查点（2026-12-10 16:27）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1795**：`csvx serve` 敲完，界面自己出现——但**只在终端里**才弹, feat, accepted
  - 证据：验收：`cargo test -p csvx-cli` 的 browser 模块（`cargo test -p csvx-cli browser`） → **3 passed**；`cargo test -p csvx-cli --test docs` → **25 passed**；
  - 证据：验收：`bash scripts/check_ui_e2e.sh` → **exit=0 / `ui-e2e: ok`**，**11 段**：notice 15s · pivot 6s · tabs 8s · palette 5s
  - 证据：exportcolumns 5s · range 8s · **first-run 3s** · names 7s · freeze 8s · values 7s · focus 8s；`e2e_wiring=ok scripts=27 wired=15 exempt=12`
- **Round 1794**：首屏三键进 gate：`first-run` 5/5，**顺带抓出一次「插命令把命令切断」**, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1793**：首屏三个按钮逐个点过：`统计某一列` 原来是**静默无操作**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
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

- `9147d36d test(e2e): the three first-run buttons are clicked on every gate run`
- `02728ce7 fix(first-run): 统计某一列 was a button that did nothing`
- `751c9daa feat(first-run): the screen for 'the server is not running' hands over the command`
- `63511b5e feat(first-run): an empty folder offers a sample instead of a dead end`
- `a4a402be ci(e2e): the stage times each script, and the numbers say the cost is not startup`
- `78a37524 ci(gate): the full gate fits its budget by 17 seconds, and ui-e2e is why that matters`
- `8d5df261 test(e2e): the freeze script asks the sheet how many columns it has`
- `19a425a5 test(e2e): the names script compares the tab path, not the whole label`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
