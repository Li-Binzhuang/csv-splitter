# csvx 夜间检查点（2026-12-02 10:24）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1484**：区 HT 提示条计时规则的端到端观察，feat, accepted
  - 证据：新增 `frontend/scripts/check_notice_e2e.mjs`（`npm run test:notice`），在独立 Chrome target 里走真实路径
  - 证据：验收：`npm run test:notice` **4/4**（修复版）/ **3/4**（旧版）
  - 证据：`npm test` **625/625**
- **Round 1483**：区 HN 提示条的状态规则抽出 + 修「同一句话第二次提示会被提前清掉」，feat/fix, accepted
  - 证据：验收：`tests/notice.test.mjs` **4/4**（同文本序号必增、空文本不启动倒计时、时长在 3–10 秒内）
  - 证据：`npm test` **625/625**
  - 证据：`check_filteredit_e2e.mjs` **71/71**
- **Round 1482**：区 HR 证据计数的趋势，feat, accepted
  - 证据：验收：`scripts/write_night_checkpoint.py --self-test` **18/18**（新增趋势上升/下降/首条/重复轮更新 4 条）
  - 证据：`scripts/check_night_checkpoint.py --self-test` **11/11**（新增历史落后/历史缺失 2 条，且不再依赖真实文件）
  - 证据：真实生成：`证据计数：可核查 6 条 / 待核 3 条`、`证据趋势：当前 33%，近 1 次最高 33%`、`night_checkpoint=current`

证据计数：可核查 9 条 / 待核 0 条
证据趋势：当前 0%，上次 11% ↓，近 4 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 HU 三条 E2E 的夹具根与端口约定
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `b4234c4b docs(aoci): index the notice rules`
- `4f930850 fix(frontend): restart the notice countdown when the same line is shown again`
- `75c22e74 docs(aoci): index the evidence history`
- `ba101901 docs(checkpoint): keep the evidence counts so the trend is visible`
- `2befb8f2 docs(progress): note the tcp-ok but ssh-timeout retest`
- `6ca8e47f docs(aoci): index the evidence counter`
- `01a257c5 docs(progress): record the timed-out push verbatim`
- `8bdb5ddd docs(checkpoint): count the evidence that names a test, and fail when most does not`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
