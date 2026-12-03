# csvx 夜间检查点（2026-12-03 12:56）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1567**：区 KT 报表里不再出现本机绝对路径, fix, accepted
  - 证据：验收：`frontend/tests/reportpaths.test.mjs` **5/5**、前端全套 **782/782**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **198.3s**，`ui-visual ok 1.6s`）
- **Round 1566**：区 KS 七块面板的首个焦点 + 报表面板不再要求写表达式, feat, accepted
  - 证据：验收：`frontend/tests/reportkinds.test.mjs` **4/4**、`tests/ui-language.test.mjs` **3/3**、前端全套 **782/782**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 **195.7s**，`ui-visual ok 1.6s`）
- **Round 1565**：区 KR 焦点落在面板内容上，而不是「关闭」上, fix, accepted
  - 证据：验收：`frontend/tests/focustrap.test.mjs` **8/8**、前端全套 **782/782**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 192.9s，`ui-visual ok 1.6s`）

证据计数：可核查 6 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KU 其他面板的本机路径
- [ ] 区 KL 分卷导出的打包 ZIP
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**1**
- 工作区：有未提交改动

## 最近提交

- `6323926b fix(report): the report shows the file name, not the machine's absolute path`
- `c719e363 docs(aoci): index the report buttons`
- `5288bef6 docs: KS gate numbers`
- `2831badd feat(report): the report panel offers buttons instead of a syntax to memorise`
- `60097bce docs(aoci): index the content-first focus rule`
- `e7d5c611 docs: KR gate numbers`
- `65191ef1 fix(ui): focus lands on the panel's first control, not the close button`
- `be73e961 docs(aoci): index the focus handoff and the scanner fix`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
