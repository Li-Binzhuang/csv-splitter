# csvx 夜间检查点（2026-12-09 14:01）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1710**：想给 docs flag 判据做个「本地快照」，做了一半发现它必然说谎，删掉, test, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` → **25 passed**；`bash scripts/dev.sh gate` → **`== gate passed ==`**（28 段）
  - 证据：三、**改用的办法**：本地直接跑那一条真实测试（`cargo test -p csvx-cli --test docs`，约 7 秒），而不是再造一个近似物
  - 证据（待核）：二、**为什么删掉**：复刻出来的判据**与真正的判据不一致**——它一次报 4 个、真正只报 1 个；改成分词后报的又是另外 3 个，且与 Rust 的实现仍有出入
- **Round 1709**：CI 又抓到我一次「文档里写了不存在的 flag」；网络恢复后 22 笔全部推送成功
  - 证据：报「进度文件里出现了更新模式的选项名」；修后本地 `cargo test -p csvx-cli --test docs` → **25 passed**
- **Round 1708**：`区 MH` 体积/耗时基线进 gate：`volume-baseline` 阶段, test, accepted
  - 证据：验收：新脚本 `scripts/check_volume_baseline.py` —— `--self-test` → **`volume_baseline_self_test=ok`**（三条判据：带内通过 / 体积越界报错 / 成员数不符报错）；
  - 证据：随后不带参数跑 → **`volume_baseline bytes=35128494 seconds=5.268 members=10 fixture_ms=1248`**，exit 0；
  - 证据：`bash scripts/dev.sh gate` → **`== volume-baseline ok (7.1s) ==`**，整轮 **`== gate passed ==`**；基线从 27 → **28 段**

证据计数：可核查 6 条 / 待核 1 条
证据趋势：当前 14%，上次 29% ↓，近 30 次最高 50%
跳过（最近 2 天）：ui-visual ×6（最近 2026-12-09 14:01，baseline is from another renderer）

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
- [ ] 区 MZ 失败任务的「重试」按钮
- [ ] 区 MY 报表面板的 404/422 文案
- [ ] 区 MU 其它无撤销入口的写入
- [ ] 区 MI 趋势判据的回归基线
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `a3422073 docs: round 1709 — CI caught a flag name again, and the 22-commit backlog pushed`
- `aeb9b88e fix(docs): the volume-baseline record names its script, so the flag guard passes`
- `09b3e189 feat(gate): a volume baseline stage, so a 5M-row pack cannot silently double`
- `dab60fc7 test(perf): concurrent packing is linear to 128 requests, with identical bytes`
- `f2841b05 docs: round 1706 — skip records are windowed, and the line says which window`
- `d38537e7 fix(gate): the skip summary says which window it counted`
- `88ecfac5 docs: round 1705 — gate green, and both red stages were noise or wording`
- `76c57d03 docs: round 1704 — the pack refusal path joins the shared parser`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
