# csvx 夜间检查点（2026-12-02 05:30）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1475**：区 HC 检查点里的数字可追溯，feat, accepted
  - 证据：`write_night_checkpoint.py` 现在从每轮正文里**抽取带数字的句子**作为「证据」，最多 3 条、每条 ≤160 字并去掉尾部标点
  - 证据：验收：writer 自测 **10/10**（新增 3 条：证据能抽到、纯「本轮做完了」不算证据、`serve 套件 200/200 通过` 算证据）
  - 证据：guard 自测 **6/6**（新增「轮次没有证据」一档）
- **Round 1474**：区 HG 像素级视觉回归，feat, accepted
  - 证据：新增 `frontend/scripts/check_visual_e2e.mjs`（`npm run test:visual`）：用 CDP 截图两张关键状态
  - 证据：实测：干净重跑 **differing=0/114400（0.00%）**
  - 证据：关掉光标环（`box-shadow:none`）后 **440 像素（0.38%）→ FAIL**
- **Round 1473**：区 HH `whereAny`(OR) 多子句的行号映射，feat, accepted
  - 证据：实测（5 行 fixture）：`whereAny=city=CDMX|city=Puebla` → ids `1,2,3,5`、`rowIds=[0,1,2,4]`
  - 证据：serve **200/200**、docs 25/25
  - 证据：API.md 已把 rowIds 的适用范围改成「单条件 / 复合 / OR / 排序 / 以及与排序的组合」，只剩已编辑表仍不返回

## 未完成（结构不同的多项）

- [ ] 区 HI 前端「为什么不能编辑」的可操作提示
- [ ] 区 HJ 视觉基线的漂移可见性
- [ ] 区 HK 证据抽取的可核查性
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `0b5a16bf docs(aoci): index the pixel baselines`
- `e62b88e0 test(frontend): compare pixels against baselines a machine can own`
- `208473c8 docs(aoci): index the any-of row mapping`
- `5a5997c8 feat(serve): map an any-of filter back to file rows`
- `49bc54d9 docs(aoci): index the sorted-write coverage`
- `4c35cad6 test(frontend): prove a sorted edit lands on the row the user saw`
- `61bf85aa docs(aoci): index the export-order coverage`
- `739d0580 test(export): prove a sorted export starts where the grid starts`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
