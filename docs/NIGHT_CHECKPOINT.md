# csvx 夜间检查点（2026-12-17 12:30）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1913**：**收尾：第三档六个命令做成决定清单（每条实测 + 明确结论，无空白行）；白天 34 笔交班**, docs, accepted
  - 证据：三、**测试**：新增 `convert_refuses_to_overwrite_like_the_other_writers`（拒绝时断言**没有** note）；19 个既有 xlsx 测试改为显式 `--overwrite`；
  - 证据：三、**测试**：`export_refuses_to_overwrite_an_existing_file`、`export_overwrites_when_told_to` 两条新钉；`cli` **558 passed**；
  - 证据：新增纯函数 `frontend/src/lib/disabledreason.ts`（`busyReason` / `columnsReason`，1 条测试）；前端 **1110 passed**
- **Round 1912**：**第一档：`convert` 同名默认拒绝（措辞一致）；第二档：目录=容器、目录内同名文件才算覆盖（决定成文）**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1911**：**写路径普查：六个 CSV 写出命令统一「同名默认拒绝」；`docs/WRITE_TARGETS.md` 成表**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 0%
跳过（最近 2 天）：ui-visual ×7（最近 2026-12-17 12:28，baseline was measured on Chrome/159.0.8154.59, this machine runs Chrome/159.0.8154.108）

## 未完成（结构不同的多项）

- [ ] 区 NW 报表**取值**的多语言
- [ ] 区 O4 `archive=zip` 是否接受 `where`
- [ ] 区 O41
- [ ] 区 O42
- [ ] 区 O39
- [ ] 区 O35
- [ ] 区 O36
- [~] 区 IX 负载抖动（部分）
- [~] 区 MQ 其余导出入口也带字节提示（部分）
- [~] 区 MC 筛选 0 行的空态给一键清除（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `27135dad8 docs(write-targets): the one place the refusal might be too strict, written down while it is still fresh`
- `884c55f9d docs(write-targets): the six unchecked writers now have a decision each, and none of them is blank`
- `f41215922 fix(cli): convert refuses to overwrite unless told to, and no longer says it is overwriting while refusing`
- `45694b4af fix(cli): six CSV writers refuse to overwrite by default, with the same wording as export and filter`
- `b1208ace8 fix(cli): filter -o refuses an existing output unless --overwrite is given`
- `968525ced fix(cli): exporting to a path that already exists is refused unless --overwrite is given`
- `e27b2a1a5 fix(ui): a finished export says which file it wrote and where it went`
- `2a7587e36 fix(ui): the reasons on grey buttons are now certain, and readable without hovering`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
