# csvx 夜间检查点（2026-12-03 19:10）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1595**：区 LU：让打包可复现，续传才谈得上「安全」, fix, accepted
  - 证据：验收：`cargo test -p csvx-core pack` 通过（新增「打包两次必须字节相同」断言）、`cargo clippy -D warnings` 干净、`cargo fmt --check` 干净
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 205s 级，`ui-e2e ok 17.1s`、`ui-visual ok 12.2s`）
  - 证据：五、**顺手修掉一个偶发红灯**：同一次 gate 里 `window_cache_tests::a_window_is_reused_and_invalidated_by_data_or_journal` 红了一次
- **Round 1594**：区 LT：把「多文件下载」和「取消后再打包」在真浏览器里跑一遍, accepted
  - 证据：验收：`bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **205.6s**，`ui-e2e ok 16.5s`、`ui-visual ok 12.4s`）、前端全套 **859/859**（无代码改动，本轮是验证型）
  - 证据（待核）：落盘行数 **100,001 / 100,001 / 50,003 = 250,005**（250,000 数据行 + 3 个表头），每卷都以 `id,city,amount` 开头——
  - 证据（待核）：二、**取消后再打包**：限速 100 KB/s 打到 **19%（272 KB / 1.4 MB）** 取消（提示「已取消打包，已保留 272 KB，可继续」）
- **Round 1593**：区 LS：三条下载路径终于共用一套名字规则, fix, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **15/15**（新增 5 条卷名用例）、前端全套 **859/859**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **208.0s**，`ui-e2e ok 16.7s`、`ui-visual ok 12.5s`）
  - 证据（待核）：四、**未做的部分**：分卷「按序下载」的多文件落盘没在 headless 里跑（会下 3 个文件），卷名由单测覆盖

证据计数：可核查 6 条 / 待核 3 条
证据趋势：当前 33%，上次 44% ↓，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LV 打包文件的日期语义
- [ ] 区 LK 视觉基线的 CI 可复现性
- [ ] 区 LX 分卷导出的类型有损
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `f55f4630 test(core): serialise the window-cache sampling so the gate stops flaking`
- `6ac053f4 fix(pack): the same rows pack to the same bytes, so a resumed archive can be trusted`
- `c8c464f5 docs: the download-verification round`
- `676c04a1 docs(aoci): index the shared download-name rule`
- `96cf024a docs: the naming-unification round`
- `612c73b9 fix(export): volume and archive names share the single-export normaliser`
- `eefc93c2 docs(aoci): index the download-name normaliser`
- `b88da2e6 docs: the export-name round`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
