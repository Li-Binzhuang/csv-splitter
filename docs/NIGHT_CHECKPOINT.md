# csvx 夜间检查点（2026-12-08 15:01）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1653**：新风险面：数据丢失清单 + 写盘拒绝说人话, fix, accepted
  - 证据：验收：`frontend/tests/errors.test.mjs` **11 passed**、前端全套 **904/904**、`typecheck=ok`；新文档 `docs/DATA_LOSS_AUDIT.md`（7 条风险面 + 实测量 + 复现命令）
  - 证据：验收：`frontend/tests/errors.test.mjs` **10 passed**、前端全套 **897/897**、`typecheck=ok`；文档 `docs/TRUNCATION_AUDIT.md` 新建（13 个入口 + 复现脚本）
  - 证据：验收：前端全套 **896/896**、`typecheck=ok`；服务端实测 + 真机（`walk_264b.mjs`，2,000,000 行）
- **Round 1652**：清单清零：两项审计写进 `docs/TRUNCATION_AUDIT.md`, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1651**：图表是对全表的精确汇总——并把这件事说出来, feat, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 NB：生成夹具这条路上的 24 条断言复跑
- [ ] 区 OA 关闭页面时未提交草稿的提醒
- [ ] 区 OB 导出失败残留文件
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

- `d3e264ba test(e2e): the big sheet is generated, not remembered`
- `62d7d43b docs: the truncation audit as a table, plus the empty-worksheet message`
- `ffed21e2 feat(charts): a chart says how many rows it aggregated`
- `90692c53 fix(ui): seven batch refusals read in Chinese, and a refusal is not a write failure`
- `7a80133b fix(partition): the refusal names the column and the way out, not a CLI flag`
- `450b2a3d fix(report): say what the report's sample column means, where it is read`
- `0c7240b9 fix(chart): a chart that refuses says why in Chinese, and drops the CLI flag`
- `2cbe8eeb docs(progress): only two export paths truncate; every file-writing job is complete`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
