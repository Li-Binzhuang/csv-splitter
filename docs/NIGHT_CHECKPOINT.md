# csvx 夜间检查点（2026-12-02 13:30）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1509**：区 IP 首屏图表行减负，feat, accepted
  - 证据：验收：`frontend/tests/chartnav.test.mjs` **4/4**（新增 boardHead 四条）、前端全套 **633/633**、`check_notice_e2e` **4/4**
  - 证据：全量 `bash scripts/dev.sh gate` **`== gate passed ==`**（26 段 205.9s，视觉基线未受影响——裁剪区就是表格本身）
  - 证据：改前首屏这一行有 **7 个元素、其中 4 个当场没用**（见 `frontend/scripts/check_visual_e2e.mjs` 截图对比）：`图表`、`插入图表…`（禁用）、提示语、`点击历史 0`
- **Round 1508**：导出上限说清楚 + 修掉双扩展名，fix, accepted
  - 证据：验收：前端 **632/632**、`check_notice_e2e` **4/4**、全量 gate **`== gate passed ==`**（26 段 203.5s）
  - 证据：浏览器实测（`frontend/scripts/check_notice_e2e.mjs` 同栈）：GBK 导出后页脚显示 `已导出 CSV · GBK · 前 100,000 行（共 5,000,000 行，其余 4,900,000 行未包含）`，下载文件叫 **`big-gbk.csv`**
  - 证据：测试：`frontend/tests/filteredexport.test.mjs` **4/4**（新增双扩展名与 GBK 撞名两条断言）
- **Round 1507**：走查导出/再导入：下载文件名改成表名，fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve` **201/201**
  - 证据：**同时验证了导出内容是真货**（`frontend/tests/filteredexport.test.mjs` 覆盖命名，内容用 python zipfile/csv 校验）：xlsx 打开是 501 行的真工作簿（含「北京」）
  - 证据（待核）：全量 gate **`== gate passed ==`**（26 段 206.7s）

证据计数：可核查 8 条 / 待核 1 条
证据趋势：当前 11%，上次 44% ↓，近 29 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IR 空状态与首次使用引导
- [ ] 区 IQ 分卷导出
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `6705f80f docs(aoci): index the honest export wording`
- `67357e02 fix(export): say how many rows did not make it, and stop saving orders.csv.csv`
- `c87b669a docs(aoci): index the export naming rule`
- `d5d82301 fix(export): name downloads after the sheet, not result.xlsx every time`
- `42e47825 docs(aoci): index the readable write confirmation`
- `5d9c4101 fix(ui): the write confirmation reads like a sentence, not a debug dump`
- `d7bf4fae docs(aoci): index the walkthrough fixes`
- `3e6eb9f1 fix(ui): exports no longer lie about an empty filtered view, and the chrome speaks one language`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
