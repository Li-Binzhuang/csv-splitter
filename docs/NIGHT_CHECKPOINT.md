# csvx 夜间检查点（2026-12-02 10:07）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1481**：区 HQ 待核证据的收敛指标，feat, accepted
  - 证据：待核占比 > 50% 即报 `most evidence is unverified: M of K lines name no test` 并退出 1
  - 证据：「writer 自测 13/13」「前端 621/621」这类改写为带脚本/命令的形式，变成 **7 / 2**（`night_checkpoint=current`）
  - 证据（待核）：首次真实跑就红：`可核查 4 条 / 待核 5 条` —— 说明这条指标当场有效，随后把最近三轮里
- **Round 1480**：区 HK 证据要能对上测试名，feat, accepted
  - 证据：否则报 `round N has only unverified numbers (nothing names a test)`
  - 证据：验收：`scripts/write_night_checkpoint.py --self-test` **13/13**（新增：命名测试算可核查、`耗时 1172 ms` 算待核、脚本路径算可核查）
  - 证据：`scripts/check_night_checkpoint.py --self-test` **8/8**（新增「只有裸数字」一档）
- **Round 1479**：区 HJ 视觉基线带构建身份，feat, accepted
  - 证据：实测三步都跑到了（`frontend/scripts/check_visual_e2e.mjs`）：无改动 css 哈希不变（2/2 pass）
  - 证据（待核）：改一个真实 CSS 值后哈希变、像素仍一致（2/2 pass + 漂移提示）
  - 证据（待核）：再叠加「关掉光标环」→ 同一脚本报 `0.38% FAIL` + `moved AND changed` 提示

证据计数：可核查 6 条 / 待核 3 条

## 未完成（结构不同的多项）

- [ ] 区 HN 组件内状态逻辑的纯函数化清单
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 HR 证据计数的时间趋势
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**2**
- 工作区：有未提交改动

## 最近提交

- `01a257c5 docs(progress): record the timed-out push verbatim`
- `8bdb5ddd docs(checkpoint): count the evidence that names a test, and fail when most does not`
- `1297709c docs(aoci): index the named-evidence rule`
- `650e1bcf docs(checkpoint): separate evidence that names a test from a number alone`
- `8b6b1f51 docs(aoci): index the build-stamped baselines`
- `37e509d3 test(visual): record which build a pixel baseline came from`
- `5511288c docs(aoci): index the single view-store rule`
- `dea8903b refactor(frontend): give the view store one rule instead of a branch in an effect`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
