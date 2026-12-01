# csvx 夜间检查点（2026-12-02 05:19）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1471**：区 HF 排序视图的导出与网格同序，验证轮 accepted
- **Round 1470**：区 HE 排序+筛选组合也返回文件行号，feat, accepted
- **Round 1469**：区 HB 检查点纳入 gate，feat, accepted

## 未完成（结构不同的多项）

- [ ] 区 HD 排序视图写入落点的端到端断言
- [ ] 区 HG 截图/视觉回归的可执行化
- [ ] 区 HC 检查点里的数字来源可追溯
- [~] 区 FL2 行号映射的三个坑（部分）
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `739d0580 test(export): prove a sorted export starts where the grid starts`
- `cc19fcd1 docs(aoci): index the filter-then-sort row mapping`
- `f94ed934 feat(serve): map a filtered and sorted page back to its file rows`
- `8c17b476 docs(aoci): index the checkpoint guard`
- `4f2a6ae4 docs(progress): keep a third structural item on the roadmap`
- `edf923e4 feat(gate): fail when the nightly checkpoint lags the roadmap`
- `8ee6b9a1 docs(aoci): index the ordered row mapping`
- `be0bf55c feat(serve): map a sorted page back to its file rows`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
