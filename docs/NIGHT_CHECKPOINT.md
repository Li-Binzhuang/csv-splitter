# csvx 夜间检查点（2026-12-08 10:07）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1642**：「两次 commit 合成一次」这个前提已经不成立；基准现在 1.12 帧, test, accepted
  - 证据：验收：`frontend/scripts/bench_scroll.mjs 7 9333 'row2000000'`（2,000,000 行 × 6 列、92 MB、压缩滚动）——
  - 证据：验收：`frontend/tests/errors.test.mjs` **7 passed**（新增 `familiar backend failures read in Chinese, without changing the API`）、前端全套 **891/891**、`typecheck=ok`
  - 证据：验收：`cargo test -p csvx-cli --test serve a_transaction_with_an_unreadable_entry_changes_nothing` 通过、serve 套件 **219 passed**、core 套件 **933 passed**；
- **Round 1641**：GBK 文件本来就能直接打开——`is not valid UTF-8` 只在真坏时出现, test, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1640**：后端常遇的英文报错，在前端翻成中文, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 56%

## 未完成（结构不同的多项）

- [ ] 区 NS 混合编码文件的乱码提醒
- [ ] 区 NL `refreshMeta` 里两路都要行数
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
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `7dcb79ad docs(progress): GBK sheets open as-is; the UTF-8 error only fires on real damage`
- `0de569fc fix(ui): three backend sentences users meet are read in Chinese`
- `1c2f1ef7 fix(core): a refused transaction says nothing was applied, in words a person reads`
- `a355472c fix(sheet): the single-cell edit refuses a value with a semicolon too`
- `78a41ee4 fix(sheet): a value with a semicolon can no longer become two writes`
- `e76d503a docs(progress): a 2x2 range fill writes exactly what the preview promised`
- `7f62f045 fix(ui): 预览填充 works for a single selected cell`
- `8e12cebd fix(api): two identical row windows in flight are one request`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
