# 输出完整性审计（截断 vs 拒绝）

问题：用户以为拿到全部数据，实际拿到的是前缀，而且没有提示。这类 bug 比崩溃更危险，因为它不响。

方法：对 2,000,000 行 × 6 列夹具（`/tmp/bench253/big.csv`）逐个入口真跑，数行数、数文件成员，不靠读代码推断。

## 结论表

| 入口 | 实测 | 行为 | 安全性 |
|---|---|---|---|
| `/export`（无筛选） | 2,000,001 行 | 字节拷贝整表 | 安全 |
| `/export&where=…&limit=100000` | 100,001 行（匹配 181,819） | **截断**，上限 100,000 | 界面已在两处说明并指向分卷 |
| 快捷「导出 CSV」+ 2,495,000 行筛选 | **无文件**，先给中文拒绝；确认「只导出前 100,000 行」后才得 100,001 行 / 1,424,786 B | 快捷导出现在拒绝，不再静默写前缀；出口是**两个具名按钮**（只导前 100k / 改用分卷导出）| **有机制**（拒绝 + `cappedexport.test.mjs`，见下） |
| `/columns` | 2,000,001 行 | 全量重写 | 安全 |
| `/copy` | 2,000,001 行 | 全量复制 | 安全 |
| `/dedupe&by=city` | 12 行（11 组 + 表头） | 按定义合并 | 安全 |
| `/dedupe&by=id`（2,000,000 个不同键） | **2,000,001 行** | 全量输出，`DEFAULT_MAX_KEYS = 100_000_000` | 安全 |
| `/partition&by=city` | tar 内 11 个 `.zst`，city0 181,819 / city1 181,820 行 | 全量拆分 | 安全 |
| `/partition&by=id` | job `failed`，**不写任何文件** | 超 512 个分区**拒绝** | 安全（拒绝而非截断） |
| `/report&specText=summary` | `rows: 2000000`，0.33 s | 走 CLI 全表 | 安全 |
| `/report` 的 `columns` 小节 | 每列带 `sampled` 数字 | 采样但**写在表里** | 安全（已加界面说明） |
| `/gate` | `rows: 2000000` | 全表扫描 | 安全 |
| `/chart` | `rows: 2000000`；city0 = 45,454,590 = SQL 同值 | 全表聚合；类别超 5,000 **拒绝** | 安全（卡片已显示依据） |
| `/xlsx` | 一次转**一个**工作表；面板 tab 栏标明当前表 | 不合并、不隐藏 | 安全（空表另有提示） |
| `xlsx` 编辑 | 写入 `*.csvx-edit.xlsx` 旁挂文件，原文件只读 | 不覆盖原件 | 安全 |

## 两类「截断」的处置

1. **带筛选的导出**：受 `sql.rs` 的 `clamp(1, 100_000)` 限制。界面在导出链接旁给出说明，并在筛选结果超过上限时弹一次提示条（`Round 1645`）。
2. **xlsx / json / ndjson 转换**：同一 SQL 通道。对话框改为先问 `/sheet` 拿真实行数，请求 `min(行数, 100_000)`，并在被钳时说明上限与出路（分卷导出）（`Round 1643`）。

**其余全部是「全量」或「拒绝」**：没有任何入口会在不说明的情况下少给数据。

## 复现

```bash
mkdir -p /tmp/bench253 && python3 - <<'PY'
with open("/tmp/bench253/big.csv", "w") as f:
    f.write("id,city,amount,sku,note,day\n")
    for i in range(1, 2_000_001):
        f.write(f"row{i},city{i % 11},{i % 500}.50,sku{i % 997},note {i % 13},2026-0{i % 9 + 1}-1{i % 9}\n")
PY
./target/debug/csvx serve --root /tmp/bench253 --addr 127.0.0.1:8884 &
# 逐个入口沿用上表命令；行数用 `wc -l`，xlsx 用 `unzip -p … | grep -c '<row '`
```

## 会写出文件的入口：逐条结论（2026-12-18）

| 入口 | 上限 | 结论 |
|---|---|---|
| 快捷「导出」（CSV / TSV / CSV-GBK / xlsx / JSON / NDJSON） | 单文件 100,000 | **走守卫**：超过上限不下载，拒绝带数字 + 具名「只导出前 100,000 行」 |
| 页脚 CSV / xlsx / JSON / NDJSON | 单文件 100,000 | **走守卫**：这些 `<a href=…>` 已改为按钮，统一进 `runExport`；右键/新标签不再能绕过 |
| 导出列对话框 | 用户可选 1k / 1w / 10w | **有上限但明示**：显示上限、截断警告与「分卷导出」出口；不静默 |
| 分卷导出（`/export` + `start`/`limit`） | 每卷 100k/200k/500k | **有上限但按卷全量**：25 个具名 `huge-partN.csv`，不是少文件 |
| `/export` 裸路由（无 `limit`） | 默认 100,000 | **有上限**：UI 的每条导出 URL 都带显式 limit；这是 API 调用方自己传入的契约，不是界面入口 |
| `/copy` / `/convert` / `/download` | 无 | **无上限**（复制/转换/字节下载整表） |
| `/report` / `/chart` | 无 | **无上限**（全表扫描/聚合；图表只返回数据，不写 CSV） |
| `/report` 的 columns 小节 | 采样 | **采样但明写**（表内 `sampled`，非文件截断） |

**机制（不只是修一处）**：`frontend/tests/cappedexport.test.mjs` 同时断言：
1. 2,495,000 > 100,000 时返回带两个数字和具名动作的拒绝；
2. `DataTable.runExport` 在**构造下载 URL 之前**调用拒绝；
2b. 第二个动作 `改用分卷导出` 触发的是 `setPartsOpen(true)`，不是 `filteredExportUrl`；
3. 拒绝的 `setNotice` 必须带 `refusal.message` 与 `refusal.actionLabel`；
4. 页脚四个格式没有 `href={filteredExportUrl(...)}` 可绕过。

**注入验证**：把 `if (limit === undefined && refusal)` 临时改成 `if (false && refusal)`，测试 **红**；恢复后 **绿**。
所以下一次有人把拒绝删掉或改成静默，测试会先挡住，而不是靠读者记得这条规则。
