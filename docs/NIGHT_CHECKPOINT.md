# csvx 夜间检查点（2026-12-03 17:51）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1584**：区 LJ + 区 IN：两条都验完，无 bug, accepted
  - 证据：验收：`frontend/tests/visualjudge.test.mjs` **10/10**、`bash scripts/check_visual_gate.sh` **2/2**（`same=2 suspect=0 changed=0`）
  - 证据：前端全套 **844/844**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **214.8s**，`ui-e2e ok 17.3s`、`ui-visual ok 12.1s`）
  - 证据：二、**区 IN（视觉基线该不该更新）**：`visualjudge.mjs` 的三判在 gate 阶段真实输出 `verdicts same=2 suspect=0 changed=0`
- **Round 1583**：区 LI：压缩表筛选后正确退出压缩并回到顶部, accepted
  - 证据：验收：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **226.0s**，`ui-e2e ok 17.8s`、`ui-visual ok 12.5s`）、前端全套 **844/844**、AOCI `aligned`（**645** 条）
  - 证据：实测（3,000,000 行 `huge.csv`，1200×800，探针 `walk_li.mjs`）：先拖到底（`scrollTop` 32,999,784，可见 2,999,980–3,000,000）
  - 证据：另：AOCI 这一轮收口完成——14 个目标 + 1 个兄弟批次全部 apply，`terminal_proof.governance_result = aligned`，索引 **645** 条
- **Round 1582**：区 LH：压缩滚动的边界都对，并给用户一句人话, feat, accepted
  - 证据：验收：`frontend/tests/scrollmap.test.mjs` **7/7**（新增压缩提示断言）、前端全套 **844/844**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **220.0s**，`ui-e2e ok 18.0s…
  - 证据：一、**边界实测**（3,000,000 行 `huge.csv`，真实 Chrome + 真 `csvx serve`，探针 `walk_lh.mjs`）
  - 证据（待核）：在状态栏显示「滚动已压缩：同样的拖动距离覆盖约 **2.2** 倍的行，拖到底即末行」（3,000,000×24.5 / 33,000,000 ≈ 2.2）

证据计数：可核查 8 条 / 待核 1 条
证据趋势：当前 11%，上次 11% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LK 视觉基线的 CI 可复现性
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 LX 分卷导出的类型有损
- [ ] 区 LY 分卷导出的 ZIP 入口
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `57a9e7d4 docs: the filter-vs-compression round, with its numbers`
- `2ca9ae84 docs(aoci): align the cognition index with the scroll work (645 entries)`
- `965444b2 docs: close the compressed-scroll round with its numbers`
- `6551e45d feat(status): say out loud when the scrollbar covers more than one row per pixel`
- `63d6e446 docs: close the keyboard check and name what blocks the cognition batch`
- `b3a56095 fix(gate): visual stage passes its own CDP port and starts Chrome with no-sandbox`
- `227754b8 docs: say why the cognition batch waits for the rust diff`
- `095f2370 docs: close LW with before/after numbers`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
