# csvx 夜间检查点（2026-12-02 05:03）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1468**：区 GX/FL3 排序视图的精确文件行号，feat, accepted
- **Round 1467**：区 FU 夜间检查点自动化，feat, accepted
- **Round 1466**：区 GX 可行性验证：DuckDB 这条路走不通，记下证据；本轮改交付别的，accepted-as-negative

## 未完成（结构不同的多项）

- [ ] 区 HD 排序视图写入落点的端到端断言
- [ ] 区 HB 夜间检查点纳入 gate
- [ ] 区 HC 检查点里的数字来源可追溯
- [~] 区 FL2 行号映射的三个坑（部分）
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `b1d35337 docs(aoci): index the generated nightly checkpoint`
- `038bbfbc docs(progress): keep three unfinished structural items on the roadmap`
- `bca35497 feat(scripts): generate the nightly checkpoint instead of typing it`
- `dd3f4745 docs(progress): record why the DuckDB row-number route does not work`
- `b9dc5346 docs(aoci): index the matched-row index`
- `dfb00a30 docs(progress): keep the budget flags next to their script`
- `bf9c7d45 perf(serve): index the matched rows once per filter instead of per page`
- `17f415ab docs(aoci): index the executable budget gate and the export limit fix`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
