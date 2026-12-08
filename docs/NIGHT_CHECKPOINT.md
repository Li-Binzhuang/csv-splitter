# csvx 夜间检查点（2026-12-08 12:31）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1648**：报告里的 `sampled` 行话，在前端加了说明, fix, accepted
  - 证据：验收：前端 `tests/ui-language.test.mjs` **5 passed**、全套 **895/895**、`typecheck=ok`；真机（`walk_261.mjs`，2,000,000 行）
  - 证据：验收：`frontend/tests/errors.test.mjs` **8 passed**（新增 `a chart with too many categories explains itself without --flags`）、前端全套 **895/895**、`typecheck=ok`
  - 证据：验收：`frontend/tests/exportedges.test.mjs` **6 passed**（新增 `an export larger than one download says so`）、前端全套 **894/894**、`typecheck=ok`；
- **Round 1647**：截断清单：四个入口逐个核对，只有一处的「话」要改, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1646**：把「悄悄截断」这一族扫了一遍：只有两处会截，其余都完整, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 NY 报告本身是英文
- [ ] 区 NW 图表取数是否也截断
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

- `0c7240b9 fix(chart): a chart that refuses says why in Chinese, and drops the CLI flag`
- `2cbe8eeb docs(progress): only two export paths truncate; every file-writing job is complete`
- `ac2e93ac fix(export): a filtered export past 100,000 rows says it is a prefix`
- `75e230e4 fix(convert): the row ceiling belongs to the format, not to the dialog`
- `4d0d1381 test(export): the E2E opens the archive the browser saved, not a second request`
- `1524c233 docs(progress): note the push failure on the conversion fix`
- `d096e433 fix(convert): 全部行 meant 1,000 rows, and xlsx stops at 100,000`
- `4e6c6f84 test(perf): the scroll sentinel is an argument, and the current reading is 1.12 frames`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
