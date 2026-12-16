# csvx 夜间检查点（2026-12-17 00:01）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1888**：**把 A2「只响一半」从「没有机制」变成有守卫（并写明为什么先不做 B）**, test, accepted
  - 证据：二、**机制（可挡住下一个实例）**：`frontend/tests/guards.test.mjs` 新增两条——①`onClick` 里出现 `refreshMeta` 就失败（只允许出错「重试」一处）；
  - 证据：三、**反向验证**：把年龄行按钮改回 `refreshMeta` 跑 `npm test` → **`发现 2 处 onClick 里直接调 refreshMeta`**；还原后 **1101 passed**
  - 证据：二、`DataTable`：只在 `focus` 与 `visibilitychange(visible)` 探一次，**没有定时器**（组件里仍只有既有的 500 ms 相对时间与 30 s 数据年龄两个 `setInterval`）
- **Round 1887**：**把两周的问题按「形状」归纳成 `docs/BUG_CLASSES.md`（五类、每类一行「没有机制」）**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1886**：**刷新体检收口：10 个动作全带实测；1 个曾瞄准不存在的文件、2 个曾只刷元数据（都已修）**, docs, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×5（最近 2026-12-16 21:35，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O41
- [ ] 区 O42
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

- `77e80e106 docs(bugs): the two weeks sorted by the shape of the symptom, with one honest gap per class`
- `263a516ba docs(refresh): every refresh action now carries a number, and the table closes with what went wrong`
- `f9aa50e0e fix(ui): the folder-health rescan now drops sheets that no longer exist from the selection`
- `865d2f91f fix(ui): the age-line button now reloads instead of only refreshing metadata`
- `16247ad91 feat(ui): the sheet says when it was changed while you were looking elsewhere`
- `8f88d0775 chore(gate): closing check with four document guards and the full gate green`
- `0f0bb6346 docs(queue): the stamp-probe decision now has its three numbers`
- `30f704492 docs(queue): the next decision is named, with the reason it outranks the others`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
