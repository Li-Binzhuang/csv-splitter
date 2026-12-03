# csvx 夜间检查点（2026-12-03 17:57）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1585**：区 KL：50 卷不再需要点 50 次下载, feat, accepted
  - 证据：验收：`frontend/tests/exportparts.test.mjs` **12/12**（新增 zip URL 与命名断言）、前端全套 **846/846**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **208.9s**，`ui-e2e ok 17.5s`、`ui-visual ok 12.3s`）
  - 证据（待核）：5,000,000 行的表是 **50 卷 = 50 次请求 + 50 个下载文件**，用户大概率在中途放弃
- **Round 1584**：区 LJ + 区 IN：两条都验完，无 bug, accepted
  - 证据：验收：`frontend/tests/visualjudge.test.mjs` **10/10**、`bash scripts/check_visual_gate.sh` **2/2**（`same=2 suspect=0 changed=0`）
  - 证据：前端全套 **844/844**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **214.8s**，`ui-e2e ok 17.3s`、`ui-visual ok 12.1s`）
  - 证据：二、**区 IN（视觉基线该不该更新）**：`visualjudge.mjs` 的三判在 gate 阶段真实输出 `verdicts same=2 suspect=0 changed=0`
- **Round 1583**：区 LI：压缩表筛选后正确退出压缩并回到顶部, accepted
  - 证据：验收：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **226.0s**，`ui-e2e ok 17.8s`、`ui-visual ok 12.5s`）、前端全套 **844/844**、AOCI `aligned`（**645** 条）
  - 证据：实测（3,000,000 行 `huge.csv`，1200×800，探针 `walk_li.mjs`）：先拖到底（`scrollTop` 32,999,784，可见 2,999,980–3,000,000）
  - 证据：另：AOCI 这一轮收口完成——14 个目标 + 1 个兄弟批次全部 apply，`terminal_proof.governance_result = aligned`，索引 **645** 条

证据计数：可核查 8 条 / 待核 1 条
证据趋势：当前 11%，上次 11% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 LL 打包下载的进度与取消
- [ ] 区 LK 视觉基线的 CI 可复现性
- [ ] 区 LX 分卷导出的类型有损
- [ ] 区 LY 分卷导出的 ZIP 入口
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `be3645e6 feat(export): fifty volumes become one zip download`
- `deefeb74 docs(aoci): align after the filter-tail and verdict rounds`
- `1fef9703 docs: close the filter-tail and visual-verdict rounds`
- `57a9e7d4 docs: the filter-vs-compression round, with its numbers`
- `2ca9ae84 docs(aoci): align the cognition index with the scroll work (645 entries)`
- `965444b2 docs: close the compressed-scroll round with its numbers`
- `6551e45d feat(status): say out loud when the scrollbar covers more than one row per pixel`
- `63d6e446 docs: close the keyboard check and name what blocks the cognition batch`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
