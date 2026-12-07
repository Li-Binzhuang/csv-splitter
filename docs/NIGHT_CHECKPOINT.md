# csvx 夜间检查点（2026-12-07 13:04）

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

- [ ] 区 MS 跳转对话框的英文文案清查
- [ ] 区 MX ZIP 里装了什么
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

- 未推送提交：**7**
- 工作区：有未提交改动

## 最近提交

- `b82fe4cb feat(export): one click clears the picked columns that block packing`
- `bd0f86f0 test(e2e): prove the dropped column never reaches the volume file`
- `04b3d467 feat(export): a column dropped in 导出列 stays dropped in 分卷`
- `9cd474dd feat(export): a capped note now offers the volume path, and the ZIP says what it is`
- `7432bf36 fix(export): the capped-copy note now names the sheet's exact row count`
- `4bd6901a fix(export): a capped copy no longer claims to be the whole file`
- `00190307 test(e2e): the report's print path really builds a frame and says these are new bytes`
- `57231f5c test(e2e): a real click proves the PNG export says it is not the source bytes`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
