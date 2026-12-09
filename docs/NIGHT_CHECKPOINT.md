# csvx 夜间检查点（2026-12-09 12:37）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1693**：CI 三平台：ubuntu 绿、Windows 绿、macOS 仍红但日志被自家过滤器吃掉了, fix, accepted
  - 证据：一、**顺手修的可观测性**：macOS 22 分钟的红色日志里**找不到失败的阶段名**——`gate.sh` 失败时只 grep 编译/测试噪音
  - 证据：验收：`gh run view 48219883482` → **`== stage endpoints failed after 0.3s ==`**；本机复现：移走 `target/debug/csvx` 后跑 `python3 scripts/check_endpoints.py`
  - 证据：之后移走二进制 → 跑 build 阶段 → `endpoints_checked=32 missing=[]`；全量 gate → **== gate passed ==**（27 段，`build` 0.44s / `endpoints` 2.04s）
- **Round 1692**：CI 上的 macOS gate 一直是红的：它没先构建二进制, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1691**：失败提示不再 4 秒消失；`nothing to undo/redo` 中文化, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过：ui-visual ×3（最近 2026-12-09 11:36，baseline is from another renderer）

## 未完成（结构不同的多项）

- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
- [ ] 区 ND：`openMenuItem` 的重试在「菜单本来已开」和「菜单本来已关」两种初态下各跑一次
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
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MH 体积预算回归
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

- `6cedb903 fix(gate): name the failed stage before the compiler noise`
- `691a97e7 test(frontend): the two volume buttons point at the per-volume URLs`
- `48702ba1 feat(frontend): two- and three-volume exports get their own download buttons`
- `df33a83f fix(core): process liveness compiles on Windows, where libc::kill does not exist`
- `325161cd chore: regenerate the checkpoint after round 1692`
- `3e9ab057 fix(ci): the frontend suite needs a Node that understands TypeScript`
- `f8ca4089 fix(ci): the gate builds the binary before probing routes`
- `7969f6b3 fix(ui): a failure notice waits to be read, and undo says why in Chinese`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
