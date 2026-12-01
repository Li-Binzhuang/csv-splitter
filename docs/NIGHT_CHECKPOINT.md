# csvx 夜间检查点（2026-12-02 05:41）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1476**：区 HI 拒绝编辑时给出可执行出路 + 视觉基线自带夹具，feat, accepted
  - 证据：验收：`tests/editcoords.test.mjs` **8/8**（新增 4 条：点名视图、给按钮、mapped 无提示、旧 API 等价）
  - 证据：前端 **617/617**
  - 证据：数据一变就提示重定基线（之前借别人的 t.csv，换夹具时 6.86% 假红）
- **Round 1475**：区 HC 检查点里的数字可追溯，feat, accepted
  - 证据：`write_night_checkpoint.py` 现在从每轮正文里**抽取带数字的句子**作为「证据」，最多 3 条、每条 ≤160 字并去掉尾部标点
  - 证据：验收：writer 自测 **10/10**（新增 3 条：证据能抽到、纯「本轮做完了」不算证据、`serve 套件 200/200 通过` 算证据）
  - 证据：guard 自测 **6/6**（新增「轮次没有证据」一档）
- **Round 1474**：区 HG 像素级视觉回归，feat, accepted
  - 证据：新增 `frontend/scripts/check_visual_e2e.mjs`（`npm run test:visual`）：用 CDP 截图两张关键状态
  - 证据：实测：干净重跑 **differing=0/114400（0.00%）**
  - 证据：关掉光标环（`box-shadow:none`）后 **440 像素（0.38%）→ FAIL**

## 未完成（结构不同的多项）

- [ ] 区 HL 旧 serve 的 E2E 模拟
- [ ] 区 HJ 视觉基线的漂移可见性
- [ ] 区 HK 证据抽取的可核查性
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `717ba19c docs(aoci): index the evidence-carrying checkpoint`
- `ac2104cd docs(checkpoint): every round carries the number that backs it`
- `0b5a16bf docs(aoci): index the pixel baselines`
- `e62b88e0 test(frontend): compare pixels against baselines a machine can own`
- `208473c8 docs(aoci): index the any-of row mapping`
- `5a5997c8 feat(serve): map an any-of filter back to file rows`
- `49bc54d9 docs(aoci): index the sorted-write coverage`
- `4c35cad6 test(frontend): prove a sorted edit lands on the row the user saw`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
