# 会写到「用户指定路径」的命令（12-17 白天普查）

两问：**同名会不会静默覆盖？现在拒了吗？**

## 清单

| 命令 | 用户指定路径？ | 现在的行为 | 状态 |
|---|---|---|---|
| `edit export -o` | 是 | 默认**拒绝**（码 2 + `already exists` + `hint: pass --overwrite…`）；加开关才覆盖并 `note: overwriting` | ✅ 已收口 |
| `filter -o` | 是 | 同上 | ✅ 已收口 |
| `sort -o` / `dedupe -o` / `groupby -o` / `pivot -o` / `columns -o` / `lookup -o` | 是 | 同上（同一句措辞） | ✅ 本轮收口 |
| `convert -o`（csv/tsv/ndjson/parquet/xlsx） | 是 | **仍 `note: overwriting existing` 后覆盖**（实测第二次码 0） | ⏳ 下一批 |
| `concat -o` / `merge -o` | 是 | **无存在性检查**（代码里没有 `exists()`，写路径直接写） | ⏳ 下一批 |
| `extract -o`、`report -o`、`chart -o`、`gate -o` | 是 | **同样无存在性检查** | ⏳ 下一批 |
| `partition --out`（目录 / 归档） | 是 | 目录内只在 `expected.exists()` 处检查（不是覆盖判断） | ⏳ 下一批，需先定「目录是否算已存在」 |
| `split`（写到目录） | 是 | 只检查输入存在，输出目录不挡 | ⏳ 同上 |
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
