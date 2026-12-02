# csvx 夜间检查点（2026-12-02 13:25）

本文件由 `scripts/write_night_checkpoint.py` 从 progress.md 与 git 生成，不要手改。

## 最近几轮（progress.md 记录）

- **Round 1508**：导出上限说清楚 + 修掉双扩展名，fix, accepted
  - 证据：验收：前端 **632/632**、`check_notice_e2e` **4/4**、全量 gate **`== gate passed ==`**（26 段 203.5s）
  - 证据：测试：`frontend/tests/filteredexport.test.mjs` **4/4**（新增双扩展名与 GBK 撞名两条断言）
  - 证据（待核）：浏览器实测：GBK 导出后页脚显示 `已导出 CSV · GBK · 前 100,000 行（共 5,000,000 行，其余 4,900,000 行未包含）`，下载文件叫 **`big-gbk.csv`**
- **Round 1507**：走查导出/再导入：下载文件名改成表名，fix, accepted
  - 证据：验收：`cargo test -p csvx-cli --test serve` **201/201**
  - 证据（待核）：全量 gate **`== gate passed ==`**（26 段 206.7s）
  - 证据（待核）：**同时验证了导出内容是真货**：xlsx 打开是 501 行的真工作簿（含「北京」）
- **Round 1506**：走查后半段：改格的确认面板说人话 + 类型不再英文，fix, accepted
  - 证据：验收：`npm test` **629/629**、`check_notice_e2e` **4/4**、`check_filteredit_e2e` **71/71**、全量 gate **`== gate passed ==`**（26 段 202.0s）
  - 证据：**顺手发现的一个真窟窿**：`frontend/tests/cellstatus.test.mjs` **从来没进过 `npm test`**（未登记），里面的地址断言也已过期（`B3` 实为 `B4`）
  - 证据（待核）：`预览 · 还没有写入 / 1 处修改 · 共 5,000,000 行 → 5,000,000 行（行数不变） · 影响 1 行 / 写入后可用「撤销」还原 · 记录 +0 字节 · 要么全成要么不改`

证据计数：可核查 5 条 / 待核 4 条
证据趋势：当前 44%，上次 44% →，近 28 次最高 44%

## 未完成（结构不同的多项）

- [ ] 区 HS 证据历史纳入 gate 产物
- [ ] 区 HP 视觉基线纳入 CI 路径
- [ ] 区 IQ 分卷导出
- [ ] 区 IP 首屏顶部那一排图表/历史控件
- [ ] 区 IN 视觉基线的「谁该更新」判据
- [~] 区 GR 手动拖拽列宽后的跟随（部分）

## 仓库状态

- 未推送提交：**0**
- 工作区：有未提交改动

## 最近提交

- `67357e02 fix(export): say how many rows did not make it, and stop saving orders.csv.csv`
- `c87b669a docs(aoci): index the export naming rule`
- `d5d82301 fix(export): name downloads after the sheet, not result.xlsx every time`
- `42e47825 docs(aoci): index the readable write confirmation`
- `5d9c4101 fix(ui): the write confirmation reads like a sentence, not a debug dump`
- `d7bf4fae docs(aoci): index the walkthrough fixes`
- `3e6eb9f1 fix(ui): exports no longer lie about an empty filtered view, and the chrome speaks one language`
- `b7522d98 docs(aoci): index the pixel gate stage`

## 怎么复核

```bash
python3 scripts/check_write_owner.py --self-test   # 写者互斥规则
bash scripts/check_layout.sh                       # 外壳布局（速度门禁）
cd frontend && npm test                            # 前端纯逻辑
```
