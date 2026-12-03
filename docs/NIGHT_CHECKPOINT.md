# csvx 夜间检查点（2026-12-03 12:50）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1566**：区 KS 七块面板的首个焦点 + 报表面板不再要求写表达式, feat, accepted
  - 证据：验收：`frontend/tests/reportkinds.test.mjs` **4/4**、`tests/ui-language.test.mjs` **3/3**、前端全套 **782/782**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **195.7s**，`ui-visual ok 1.6s`）
- **Round 1565**：区 KR 焦点落在面板内容上，而不是「关闭」上, fix, accepted
  - 证据：验收：`frontend/tests/focustrap.test.mjs` **8/8**、前端全套 **782/782**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 192.9s，`ui-visual ok 1.6s`）
- **Round 1564**：门禁自愈：把「引用提交标题」与「文档写了不存在的 flag」分开, fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` **25/25**、全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`ui-visual ok 1.7s`
  - 证据：踩坑记录：第一版把 `#[test]` 和新函数写到了一起（「functions used as tests can not have any arguments」）

证据计数：可核查 6 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KT 报表里的绝对路径
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `2831badd feat(report): the report panel offers buttons instead of a syntax to memorise`
- `60097bce docs(aoci): index the content-first focus rule`
- `e7d5c611 docs: KR gate numbers`
- `65191ef1 fix(ui): focus lands on the panel's first control, not the close button`
- `be73e961 docs(aoci): index the focus handoff and the scanner fix`
- `47f136ab docs: record the gate self-heal round`
- `6facd55f docs(progress): Round 1564 delivers 区 KR, opens 区 KS`
- `89b045da test(e2e): assert the drawer opens onto its panel; launch Chrome with --no-sandbox`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
