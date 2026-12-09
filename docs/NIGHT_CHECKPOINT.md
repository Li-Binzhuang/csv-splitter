# csvx 夜间检查点（2026-12-09 14:27）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1712**：`区 MI` 趋势判据用真实历史回放验证：30 轮里 27 判 ok、1 判 drifting、0 判 worsening, test, accepted
  - 证据：验收：新脚本 `scripts/replay_evidence_trend.py` → **`evidence_replay rounds=30 window=5 budget=50% verdicts={'ok': 27, 'drifting': 1, 'worsening': 0, 'unknown': 0}`**
  - 证据：**`evidence_replay=ok`**；接进 gate 后 **`== stage evidence-replay`** 通过，整轮 **`== gate passed ==`**（29 段）
  - 证据（待核）：二、**结果**：30 轮里唯一一次 `drifting` 出现在早期，之后稳定 `ok`；真实历史**没有**触发 `worsening`——说明阈值不是靠「假想灾难」调的
- **Round 1711**：格式转换的失败提示也接统一解析器——第 4 处「打印 JSON」, fix, accepted
  - 证据：验收：前端 **931/931**（`convert.test.mjs` 5 passed 新增「a refused conversion says why, without the JSON」）、`typecheck=ok`
  - 证据（待核）：三、**这一类已经第 4 次**（导出、报告、打包、转换）：**只要有人在组件里手写「失败文案」，就会再长出一次**；
- **Round 1710**：想给 docs flag 判据做个「本地快照」，做了一半发现它必然说谎，删掉, test, accepted
  - 证据：验收：`cargo test -p csvx-cli --test docs` → **25 passed**；`bash scripts/dev.sh gate` → **`== gate passed ==`**（28 段）
  - 证据：三、**改用的办法**：本地直接跑那一条真实测试（`cargo test -p csvx-cli --test docs`，约 7 秒），而不是再造一个近似物
  - 证据（待核）：二、**为什么删掉**：复刻出来的判据**与真正的判据不一致**——它一次报 4 个、真正只报 1 个；改成分词后报的又是另外 3 个，且与 Rust 的实现仍有出入

证据计数：可核查 5 条 / 待核 3 条
证据趋势：当前 38%，上次 33% ↑，近 30 次最高 50%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-09 14:21，baseline is from another renderer）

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
- [ ] 区 MF CI 上真的跑一次
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `040d4576 test(gate): replay the evidence trend over the real history`
- `c161236d docs: round 1711 — the convert dialog joins the shared refusal parser`
- `cbd13d9a fix(convert): a refused conversion reads its body like every other surface`
- `d25f675d docs: round 1710 — a fast mirror of the docs guard was deleted, not kept`
- `a3422073 docs: round 1709 — CI caught a flag name again, and the 22-commit backlog pushed`
- `aeb9b88e fix(docs): the volume-baseline record names its script, so the flag guard passes`
- `09b3e189 feat(gate): a volume baseline stage, so a 5M-row pack cannot silently double`
- `dab60fc7 test(perf): concurrent packing is linear to 128 requests, with identical bytes`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
