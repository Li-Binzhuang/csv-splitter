# csvx 夜间检查点（2026-12-07 18:01）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1625**：ZIP 被拦下时给一键「改回全部列」, feat, accepted
  - 证据：验收：`check_exportcap_e2e.mjs` **19/19**（big200k.csv）：勾掉 1 列 → ZIP 被拦 → 点「改回全部列」→ 列复选框 **3/3** 全勾、ZIP 按钮 `disabled=false`；`typecheck=ok`、`npm run build` 通过
- **Round 1624**：勾掉的列真的没进卷：表头 city,amount，100,001 行, test, accepted
  - 证据：验收：`check_exportcap_e2e.mjs` **17/17**（big200k.csv，勾掉 `id`）：从分卷对话框取「下载这一卷」的 href 直接 `fetch`，表头实测 **`city,amount`**、行数 **100,001**（表头 + 100,000）；前四条界面断言与 ZIP 断言仍绿
- **Round 1623**：勾掉的列跟着走进分卷对话框, feat, accepted
  - 证据：验收：`check_exportcap_e2e.mjs` **15/15**（big200k.csv）：第一遍全选点「分卷导出全部…」→ 2 卷 + ZIP 提示带字节句；关掉重开「导出列…」勾掉 1 列再点同一按钮 → 分卷对话框 **1/3 未勾**，ZIP 按钮 `disabled=true`、理由实测「打包只支持整表的全部列：已选了部分列，清掉选列，或逐卷下载」；`check_export…

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 44% ↓，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 NA 其余写文件作业的失败说明
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MZ 浏览器真正收到的那份 ZIP
- [ ] 区 MN 前端卷数与后端卷数的一致性守卫
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
- [ ] 区 MJ 证据历史没有写入器
- [ ] 区 MO 大卷的实测证据
- [ ] 区 MF CI 上真的跑一次
- [ ] 区 MD 跳过记录的生命周期
- [ ] 区 MA 高并发打包的上限
- [~] 区 IX 负载抖动（部分）
- [~] 区 MV 区间写入的真机验证（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `d8844165 fix(export): a write failure says which file and what to change`
- `d3bc4b21 docs(progress): blocked request proves the report panel's failure message`
- `3c5409b4 docs(progress): the report panel's failure path needs a blocked request, not a dead backend`
- `1fb76443 test(e2e): the archive is opened and compared, not just announced`
- `088ed117 feat(zip): an archive can be opened, not just judged sound`
- `c89910e2 fix(report): a failed preview says why instead of going blank`
- `f78c544c fix(ui): the range bar lives outside the tools drawer`
- `e8a1b094 fix(ui): offer the range bar for a single selected cell too`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
