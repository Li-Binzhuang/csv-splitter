# 会写到「用户指定路径」的命令（12-17 白天普查）

两问：**同名会不会静默覆盖？现在拒了吗？**

## 清单

| 命令 | 用户指定路径？ | 现在的行为 | 状态 |
|---|---|---|---|
| `edit export -o` | 是 | 默认**拒绝**（码 2 + `already exists` + `hint: pass --overwrite…`）；加开关才覆盖并 `note: overwriting` | ✅ 已收口 |
| `filter -o` | 是 | 同上 | ✅ 已收口 |
| `sort -o` / `dedupe -o` / `groupby -o` / `pivot -o` / `columns -o` / `lookup -o` | 是 | 同上（同一句措辞） | ✅ 本轮收口 |
| `convert -o`（csv/tsv/ndjson/parquet/xlsx） | 是 | **默认拒绝**（码 2，同一措辞）；`--overwrite` 才替换并 `note: overwriting existing` | ✅ 本轮收口 |
| `concat -o` / `merge -o` | 是 | **无存在性检查**（代码里没有 `exists()`，写路径直接写）——**本类尚未关闭** | ⏳ 下一批 |
| `extract -o`、`report -o`、`chart -o`、`gate -o` | 是 | **同样无存在性检查**——**本类尚未关闭** | ⏳ 下一批 |
| `partition --out`（目录 / 归档） | 是 | 目录内只在 `expected.exists()` 处检查（不是覆盖判断） | 🧭 **已决定，待实现**（见下）|
| `split`（写到目录） | 是 | 只检查输入存在，输出目录不挡 | 🧭 **已决定，待实现**（见下）|
| `index --out`（`.idx`） | 名义上是，但**是衍生物** | 两次都码 0，**无提示**——叙述：**允许静默覆盖，因为它是我们自己的索引产物**，不是用户的表 | ✅ 故意允许（写明） |
| `.blocks` 分块缓存、`.journal`、`.journal.redo` | 否（我们自己放旁边） | 覆盖正常 | ✅ 故意允许（写明） |

## 本轮改了什么

六个 CSV 写出命令（`sort` / `dedupe` / `groupby` / `pivot` / `columns` / `lookup`）统一：

```
error: <path> already exists; refusing to overwrite it
hint: pass --overwrite to replace it, or choose a different -o path
```

- **措辞与 `export` / `filter` 完全一致**（同一句，不另写）；
- `--overwrite` 时才替换，并保留 `note: overwriting existing …`；
- **顺序**：先挡「写回输入文件」（那条措辞更具体：`refusing to write over the input file`），再挡同名覆盖；
- 回归 `csv_writers_refuse_to_overwrite_with_one_consistent_wording`（六条命令各跑两次 + 一次 `--overwrite`）。

## 为什么衍生物允许覆盖

`.idx` / `.blocks` / journal 系列是**我们自己放在底稿旁边的索引与日志**：它们的正确性由「内容是否最新」定义，
旧的被新的替换是**更新**而不是**丢失用户数据**。**这条是故意的**，写在这里，免得以后有人把它当漏洞。

## 下一批（按同一措辞收口）

`convert` → `concat` / `merge` → `extract` / `report` / `chart` / `gate` → `partition` / `split`。
后两个要先定「目录已存在算不算覆盖」（建议：允许写进已有目录，但**目录里同名文件拒绝**）。

## 决定：`partition` / `split` 的「已存在目录」算不算覆盖（2026-12-17 白天）

**结论：目录是容器，不算覆盖；目录里的同名文件算。**
- **允许写进已存在的目录**（不要求目录为空）；
- **目录内已有同名文件时拒绝**，措辞与其他写出命令完全相同（`already exists` + `--overwrite` + 换个 `-o`）；
- `--overwrite` 同时放开这两层（不清空目录，只替换同名文件）。

**两条理由（两面的说法都要看）**：

1. **「算覆盖」这一面的理由**：一个已有目录里可能混着上一次的产物；再写一次，新旧文件混在一起，
   用户分不清哪份是这次的结果——**这确实是风险**。所以**同名文件必须拒绝**（否则旧的会被无声替换）。
2. **「不算覆盖」这一面的理由**：目录本身**没有内容语义**，它只是容器；若要求「目录必须不存在」，
   每次重跑都要先删/改名目录（或换个名字），比风险更烦，而且**会把「目录里旧分区的残留」这个真问题藏起来**。
   分区文件名由数据决定（`city=paris.csv`），**逐个文件可判断、可拒绝**，粒度比整目录更准。

**因此**：把判断下沉到文件级，比在目录级一刀切更接近「同名冲突要么提示、要么加序号」的原意。
**未实现**：需要在 `partition` / `split` 的分区写循环前查同名文件并接同一句措辞；留到下一批，连同
`concat`/`merge`/`extract`/`report`/`chart`/`gate` 一起按同一句文案收口。

## 仍然「未关」的清单（明确标记，不含糊）

`concat`、`merge`、`extract`、`report`、`chart`、`gate` —— **本类尚未关闭**：没有任何存在性检查，
同名文件会被静默替换。下一批按同一措辞收口，每条命令一条测试。
