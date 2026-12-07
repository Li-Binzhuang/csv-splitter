# csvx 夜间检查点（2026-12-07 20:41）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1629**：基准的第二处测量错误：行号不是数据, fix, accepted
  - 证据：验收：`frontend/scripts/bench_scroll.mjs` 改为**等到真值**（fixture 里 `user5000000` 出现在数据格）后再计时，5–7 次采样
  - 证据：验收：`frontend/scripts/bench_scroll.mjs` 改用 **MutationObserver** 后重测 7 次——31.8→**15.7 / 17.0 / 17.9 / 19.3 / 20.3 / 20.6 / 21.4 ms**
  - 证据：验收：新增可复现基准 `frontend/scripts/bench_scroll.mjs`，5,000,000 行实测（7 次采样）——
- **Round 1628**：推翻上一轮的结论：33.8 ms 是测速器自己加的, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1627**：滚到底部 33.8 ms 花在哪：两帧，不是计算, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 NG 尾部数据预取
- [ ] 区 NE 基准进 gate
- [ ] 区 NC 报表超时的真实长耗时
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

- `589ffabb fix(perf): the scroll benchmark was measuring its own extra frame`
- `44f3ac92 test(perf): a reproducible scroll-to-bottom benchmark, and where the 34ms goes`
- `5fdb8b2c feat(report): a failed preview offers 重试, and stops quoting the browser`
- `0e7ba71a feat(report): the preview can be cancelled, and gives up after 20 seconds`
- `1719a7ec fix(ui): the browser's own error words are translated too`
- `fb555d9c fix(ui): job notices say 列式缓存 · 进行中, not parquet · running`
- `e0464d2f fix(export): every file-writing job explains a failed write`
- `8a187eaa fix(export): copy and dedupe explain a failed write too`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
