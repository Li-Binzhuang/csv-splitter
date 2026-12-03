# csvx 夜间检查点（2026-12-03 21:03）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1604**：区 HP：CI 里也能判「这份视觉基线还能不能用」, feat, accepted
  - 证据：验收：`frontend/scripts/check_visual_baseline.mjs` 的 `--self-test` **7/7**、前端全套 **861/861**
  - 证据：`bash scripts/check_visual_gate.sh` **2/2**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`ui-e2e ok 16.3s`、`ui-visual ok 12.6s`）
- **Round 1603**：区 MC：逐阶段也能看出「这步没测」, feat, accepted
  - 证据：验收：`scripts/lib/gate_skips.py --self-test` **0 failures**（新增 count 断言）
  - 证据：`CSVX_SKIP_VISUAL=1 bash scripts/dev.sh gate` → **`== ui-visual skipped (0.1s) ==`** 且 exit 0、正常全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **227…
  - 证据：四、**顺手**：`scripts/lib/gate_skips.py` 的 `count` 也进了自测（6 → 7 条断言），否则这个新接口没人守
- **Round 1602**：区 MB：「跳过」不再长得像「验过」, fix, accepted
  - 证据：验收：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **212.4s**，`ui-e2e ok 16.3s`、`ui-visual ok 12.5s`）
  - 证据：四、**另一处守卫命中**：progress 里有一行把 `gate_skips.py --self-test` 写成裸文件、同行没有 `scripts/` 路径，docs 扫描器判成未实现 CLI 选项 → 补成 `scripts/lib/gate_skips.py`
  - 证据（待核）：正常门禁 **2/2**

证据计数：可核查 7 条 / 待核 1 条
证据趋势：当前 12%，上次 25% ↓，近 30 次最高 44%
跳过：ui-visual ×2（最近 2026-12-03 20:45，CSVX_SKIP_VISUAL=1）；visual ×1（最近 2026-12-03 20:30，CSVX_SKIP_VISUAL=1）

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 ME CI 里跑前端测试
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MD 巨型文件的滚动条够不到表尾
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `5e0ba6ea fix(export): refuse a pack the server cannot write, and say why in words`
- `ed66a5b9 docs(aoci): index the skip-aware gate runner`
- `4e0bba78 feat(gate): a stage that only skipped says skipped, not ok`
- `1faa528c fix(visual): a stage that could not measure reports a skip, not a pass`
- `402c7969 docs(progress): the empty-state clear is in, its browser check is next`
- `f66a9bd8 feat(ui): undo the condition from the empty state it emptied`
- `93752bea docs(progress): the skip-vs-pass round, and a one-click clear in the empty state next`
- `c9e86863 feat(gate): surface a skipped visual stage in the gate summary`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
