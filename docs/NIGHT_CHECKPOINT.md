# csvx 夜间检查点（2026-12-15 21:08）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1858**：**「照 Agent quickstart 做一遍」也成了脚本，第一版就抓到文档写错**, fix, accepted
  - 证据：`audit` 有 lines、`convert --format xlsx --highlight`、`report → xlsx`、`install_skill.sh` 装到 `$DSH_HOME`）；已进 gate（阶段 `quickstart-doc`，`gate passed`）
  - 证据：一、`editedWarning(edited, total)` 三态（0 张不显示 / 部分 / 全部），`batchconvert.test.mjs` **13 passed**，且断言**不带 `**`**
  - 证据：实测（`/tmp/jtest`）：改成 `999` 后磁盘 `t.csv` 仍是 `20`；`/rows` 读到 `999` 是因为读取时叠加 journal；
- **Round 1857**：**裁决：不做「一键清理」——理由是 0.5%，不是「先不做」**, decision, accepted
  - 证据：无（本轮正文里没有可核查的数字）
- **Round 1856**：**O59 的守卫改成「扫全份 styles.css」：只扫一段挡不住下一个同类问题**, fix, accepted
  - 证据：无（本轮正文里没有可核查的数字）

证据计数：可核查 3 条 / 待核 0 条
证据趋势：当前 0%，上次 0% →，近 30 次最高 67%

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

- `7cef9b8ff docs(queue): one-click cleanup is decided against, and the 0.5% is why`
- `9f1639c34 test(styles): the undefined-variable guard reads the whole stylesheet, and the docs guard learns what a selector is`
- `92ee77551 chore(workflow): record the gate's own end-to-end timing run before closing the day`
- `0706a74b4 feat(batch): the conversion panel says when sheets carry edits it will not carry`
- `76ad0bb10 fix(footprint): each row says when it changed, in the same words the health panel uses`
- `ffcb844a9 fix(footprint): the section band uses a real theme variable instead of a guessed one`
- `c16432898 fix(handoff): export and copy carry the edits; copying a bare csv and batch conversion do not`
- `e95f9665b docs(loss): the journal is where an edit lives, not a log about it`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
