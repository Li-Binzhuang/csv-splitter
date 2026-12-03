# csvx 夜间检查点（2026-12-03 19:00）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1594**：区 LT：把「多文件下载」和「取消后再打包」在真浏览器里跑一遍, accepted
  - 证据：验收：`bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **205.6s**，`ui-e2e ok 16.5s`、`ui-visual ok 12.4s`）、前端全套 **859/859**（无代码改动，本轮是验证型）
  - 证据（待核）：落盘行数 **100,001 / 100,001 / 50,003 = 250,005**（250,000 数据行 + 3 个表头），每卷都以 `id,city,amount` 开头——
  - 证据（待核）：二、**取消后再打包**：限速 100 KB/s 打到 **19%（272 KB / 1.4 MB）** 取消（提示「已取消打包，已保留 272 KB，可继续」）
- **Round 1593**：区 LS：三条下载路径终于共用一套名字规则, fix, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **15/15**（新增 5 条卷名用例）、前端全套 **859/859**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **208.0s**，`ui-e2e ok 16.7s`、`ui-visual ok 12.5s`）
  - 证据（待核）：四、**未做的部分**：分卷「按序下载」的多文件落盘没在 headless 里跑（会下 3 个文件），卷名由单测覆盖
- **Round 1592**：区 LR：单文件导出落了个「订单..csv」，打不开的文件名, fix, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **14/14**（新增「名字不得带双点」）、前端全套 **858/858**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **204.9s**，`ui-e2e ok 16.5s`、`ui-visual ok 12.4s`）
  - 证据（待核）：四、**顺带**：首屏三步里的「导出示例 1000 行」也从 `window.open` 改成 fetch+blob——新用户第一次点的按钮不该依赖弹窗

证据计数：可核查 5 条 / 待核 4 条
证据趋势：当前 44%，上次 22% ↑，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LU 归档时间戳的可复现性
- [ ] 区 LK 视觉基线的 CI 可复现性
- [ ] 区 LX 分卷导出的类型有损
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `676c04a1 docs(aoci): index the shared download-name rule`
- `96cf024a docs: the naming-unification round`
- `612c73b9 fix(export): volume and archive names share the single-export normaliser`
- `eefc93c2 docs(aoci): index the download-name normaliser`
- `b88da2e6 docs: the export-name round`
- `df5cabe0 fix(export): a single export lands a name you can double-click`
- `a0b8dad9 docs(aoci): index the naming contract`
- `13f3f04d style: rustfmt the naming test, and record the round`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
