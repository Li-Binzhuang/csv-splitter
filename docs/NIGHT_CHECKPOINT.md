# csvx 夜间检查点（2026-12-10 22:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1810**：Windows 红了三次的**第二个原因是我自己写的断言**: `$preview -notmatch` 作用在数组上, ci, accepted
  - 证据（待核）：验收：`gh run view 48515760855/48531452606/48546521415` 三次都报 **`preview printed no row count`**，而其中一次的日志里**明明打印了数据行**；
- **Round 1809**：列数不一致不再只是「不 panic」，而是**说人话**, feat, accepted
  - 证据：验收：`cargo test -p csvx-cli ragged_tests` → **2 passed**（`uneven_rows_are_reported_in_words_a_reader_can_act_on`、`tidy_rows_say_nothing`）；
  - 证据：`bash scripts/dev.sh gate` → **`== gate passed ==`**；实测三种输入
  - 证据（待核）：干净文件 → **无输出**；`a,b / 1,2,3` → **「注意：1 行比表头多列（第 1 行有 3 列，表头 2 列）；多出来的列按原样显示，导出不受影响」**；
- **Round 1808**：Windows CI 红了两天：`preview` 在 Windows 上**减法溢出 panic**，已修, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli table_tests` → **1 passed**（`a_row_wider_than_the_header_still_prints`）；**反例**：把修复回退后同一测试 **`attempt to subtract with overflow`、FAILED**
  - 证据：CI 证据：`gh run view 48546521415` → `thread 'main' panicked at crates\cli\src\commands\sql.rs:157:23`（`gh run list` 显示 `Windows check` 已连红 3 次：48515760855 / 48531452606 / 48546521415）
  - 证据（待核）：恢复后 **1 passed**

证据计数：可核查 4 条 / 待核 3 条
证据趋势：当前 43%，上次 22% ↑，近 30 次最高 43%
跳过（最近 2 天）：ui-visual ×4（最近 2026-12-10 22:28，baseline is from another renderer）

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

- `6c58ad9b feat(preview): when rows do not line up with the header, say so in words`
- `cd0a1aa1 fix(sql): a row wider than the header panicked when printing, and Windows CI said so`
- `641ede5f ci(progress): the handover block was growing, and three older debts were behind it`
- `8bd88e6b ci(windows): serve a frontend there and open it, because paths are the thing we cannot test here`
- `f117f2d7 test(first-run): the day-after path is 0 or 1 click, measured in a browser`
- `fc7182ba fix(first-run): the sample displaced the folder choice, and the panel left the caret behind`
- `1f395a93 feat(first-run): the strip also says how to bring your own table`
- `9536e1eb fix(frontend): the page calls the port it was served from, not a documented one`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
