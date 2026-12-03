# csvx 夜间检查点（2026-12-03 19:23）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1597**：区 LW：日期用本机的「今天」，不是 UTC 的, fix, accepted
  - 证据：验收：`cargo test -p csvx-core pack` **3 passed**（新增本地日测试）、`clippy -D warnings` / `fmt --check` 干净
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`ui-e2e ok 16.8s`、`ui-visual ok 12.2s`）
- **Round 1596**：区 LV：1980 这个谎不撒了，改成「今天 00:00」, fix, accepted
  - 证据：验收：`cargo test -p csvx-core pack` **2 passed**（新增日期换算测试）、`clippy -D warnings` / `fmt --check` 干净
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`ui-e2e ok 16.7s`、`ui-visual ok 12.2s`）
- **Round 1595**：区 LU：让打包可复现，续传才谈得上「安全」, fix, accepted
  - 证据：验收：`cargo test -p csvx-core pack` 通过（新增「打包两次必须字节相同」断言）、`cargo clippy -D warnings` 干净、`cargo fmt --check` 干净
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 205s 级，`ui-e2e ok 17.1s`、`ui-visual ok 12.2s`）
  - 证据：五、**顺手修掉一个偶发红灯**：同一次 gate 里 `window_cache_tests::a_window_is_reused_and_invalidated_by_data_or_journal` 红了一次

证据计数：可核查 7 条 / 待核 0 条
证据趋势：当前 0%，上次 25% ↓，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LX 归档日期的文档化
- [ ] 区 LK 视觉基线的 CI 可复现性
- [ ] 区 LX 分卷导出的类型有损
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `c547a5d6 fix(pack): the archive date is the user's date, not UTC's`
- `2b662612 docs(aoci): index the day-granularity archive stamp`
- `f586b5b4 docs: the archive-date round`
- `f7c89b8c fix(pack): archive entries carry today's date, and still pack byte-identically`
- `0d5101aa docs(aoci): index the reproducible packing`
- `25d5896b docs: the reproducible-packing round`
- `f55f4630 test(core): serialise the window-cache sampling so the gate stops flaking`
- `6ac053f4 fix(pack): the same rows pack to the same bytes, so a resumed archive can be trusted`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
