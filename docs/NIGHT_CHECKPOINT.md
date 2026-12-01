# csvx 夜间检查点（2026-12-02 05:53）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1479**：区 HJ 视觉基线带构建身份，feat, accepted
  - 证据：实测三步都跑到了（脚本 `frontend/scripts/check_visual_e2e.mjs`）：无改动 css 哈希不变（2/2 pass）
  - 证据：改一个真实 CSS 值后哈希变、像素仍一致（2/2 pass + 漂移提示）
  - 证据：再叠加「关掉光标环」→ `0.38% FAIL` + `moved AND changed` 提示
- **Round 1478**：区 HM 视图持久化规则抽成纯函数，refactor+test, accepted
  - 证据：验收：`tests/viewstate.test.mjs` **7/7**（新增 4 条：空视图删除且不改输入、仅排序仍然存、清一张不动别张、清空后重开为空）
  - 证据：前端 **621/621**
  - 证据：`check_oldsrv_e2e.mjs` **7/7**（`after reload: rows=44` 仍成立）
- **Round 1477**：区 HL 旧 serve 的隔离 E2E + 抖出「清掉的视图会复活」的 bug，feat/fix, accepted
  - 证据：新增 `frontend/scripts/check_oldsrv_e2e.mjs`（`npm run test:oldsrv`）：用 `/json/new` 开**独立 Chrome target**
  - 证据：在该 target 上用 CDP `Fetch` 把 `/rows` 响应里的 `rowIds` 剥掉，模拟旧 serve——这样改写不会泄漏到别的脚本
  - 证据：实测 **7/7**：`stripped rowIds from 2 response(s)` → 拒绝编辑（editor=0）→ 提示点名「筛选」→ 按钮「清除筛选并排序」

## 未完成（结构不同的多项）

- [ ] 区 HN 组件内状态逻辑的纯函数化清单
- [ ] 区 HK 证据抽取的可核查性
- [ ] 区 HP 视觉基线纳入 CI 路径
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `5511288c docs(aoci): index the single view-store rule`
- `dea8903b refactor(frontend): give the view store one rule instead of a branch in an effect`
- `28c2b63a docs(aoci): index the isolated old-serve check`
- `8562a121 test(frontend): simulate an old serve in its own tab, and clear a view for good`
- `6269cff2 docs(aoci): index the refusal advice and the owned visual fixture`
- `ba488f21 feat(frontend): offer the way out of an unmappable view`
- `717ba19c docs(aoci): index the evidence-carrying checkpoint`
- `ac2104cd docs(checkpoint): every round carries the number that backs it`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
