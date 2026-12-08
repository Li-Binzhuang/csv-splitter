# csvx 夜间检查点（2026-12-08 20:02）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1664**：走通测试：去重与门禁都在 5 步内，但两处「找到了却不懂」, fix, accepted
  - 证据：验收：前端 **905/905**、`ui-language.test.mjs` **5 passed**、`typecheck=ok`；真机（`walk_275.mjs`）
  - 证据：验收：`frontend/tests/journal.test.mjs` **4 passed`（两条断言同步更新）、前端全套 **905/905**、`typecheck=ok`
  - 证据：验收：前端全套 **905/905**、`menus.test.mjs`/`commandpalette.test.mjs` **18 passed**、`typecheck=ok`；真机（`walk_272.mjs`）
- **Round 1663**：洞察面板整块中文化 + 工具抽屉两处英文, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1662**：编辑记录面板的摘要从 `2 op(s) · can undo` 改成中文, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%

## 未完成（结构不同的多项）

- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 NY 报告本身是英文
- [ ] 区 NV 筛选导出的上限本身
- [ ] 区 NA 区 MZ 的浏览器验收 + 200k 夹具
- [ ] 区 NS 混合编码文件的乱码提醒
- [ ] 区 NL `refreshMeta` 里两路都要行数
- [ ] 区 NE 基准进 gate
- [ ] 区 NC 报表超时的真实长耗时
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MN 前端卷数与后端卷数的一致性守卫
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
- [ ] 区 MO 大卷的实测证据
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `e359763e fix(ui): the insights panel speaks Chinese, and two drawer strings do too`
- `4076b8b9 fix(ui): the journal header speaks Chinese, not op(s)/can undo/redoable`
- `afdf0527 fix(ui): the write notice says what compare-and-set meant, in Chinese`
- `c6164d64 feat(ui): 透视表 has a menu entry, and stops being an English button in a drawer`
- `3be701f0 fix(export): the edit-export job also says when it replaces a file`
- `21b5d615 fix(jobs): a write job that replaces a file says so, like the CLI does`
- `b28aef8e docs(audit): the close-path conclusions replace the open questions`
- `abf1a49a test(ui): no dialog applies its change from an onChange handler`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
