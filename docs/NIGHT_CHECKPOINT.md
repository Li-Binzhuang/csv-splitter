# csvx 夜间检查点（2026-12-02 20:19）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1553**：区 KI 帮助浮层自己会滚，标题不跟着走, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **8/8**（新增一条结构断言）、前端全套 **762/762**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 249.2s）
- **Round 1552**：区 KH 帮助里说清楚：这三个动作会先问你, feat, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **7/7**、前端全套 **762/762**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段，`gate-times` 报 `tests` 本机 1.5× 变慢，其余正常）
  - 证据（待核）：浏览器实测：浮层里三张表依次是「快捷键 15 条」「界面上这几个按钮」「会先问你一句的动作」
- **Round 1551**：区 KG 危险操作的守卫收敛成一条路, fix, accepted
  - 证据：验收：`frontend/tests/guards.test.mjs` **5/5**、前端全套 **760/760**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 223.2s）
  - 证据：**删掉它们的测试**（sheetstate.test.mjs 里那条），因为功能已不存在——留着测试就是在给死代码续命

证据计数：可核查 7 条 / 待核 1 条
证据趋势：当前 12%，上次 12% →，近 30 次最高 33%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 KJ 浮层里的搜索框
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）
- [~] 区 IX 负载抖动（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `63dfca36 docs(aoci): index the guard self-description`
- `f5f4496d feat(ui): the help names the actions that ask before they act`
- `78bb2c0a docs(aoci): index the guard paths`
- `a6b6d3e1 refactor(ui): one guard per dangerous click, indexed in one file`
- `cae933b8 docs(aoci): index the close guard`
- `2954eba4 feat(ui): closing a tab with unwritten edits asks first`
- `5e01b0b4 docs(aoci): index the tab marks`
- `7fbc4b61 feat(ui): a tab now says whether it has a filter or unwritten edits`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
