# 允许清单里的 18 条英文债务（2026-12-17）

`scripts/check_message_rules.py` 的清单不是「这些可以永远英文」，而是**已承认、还没清的债**。
数字没有意义——这 18 条各自是谁、为什么留、改它要动什么，全在这张表里。

| # | 原文 | 位置 | 用户在哪会看到 | 为什么还没改 | 改它要动什么 |
|---|---|---|---|---|---|
| 1 | `by is required` | `serve.rs:4631`（groupby）`4819`（sort）`4904`（partition） | 调 API 少传 `by` | 三条路由共用一句；本轮只清「路径/权限」一层 | 改中文 error + `docs/API.md` 对应表 + 三条路由的断言（若前端/测试引用） |
| 2 | `chunks must be positive` | `serve.rs:2494`（rotate/分卷） | 传 `chunks=0` | 参数形状提示，UI 不会产生 | 中文 + API 文档 |
| 3 | `copy needs from and to` | `serve.rs:3698`（`/edit` copy） | 复制单元格少给 `from`/`to` | 同上 | 中文 + API 文档 |
| 4 | `drop needs name` | `serve.rs:4012`（`/edit` drop） | 删列少给 `name` | 同上 | 中文 + API 文档 |
| 5 | `expr is empty` | `serve.rs:9271`（formula） | 公式表达式为空 | 前端公式框有空串校验，正常 UI 到不了 | 中文 + API 文档；确认前端空串提示一致 |
| 6 | `find is required` | `serve.rs:5853`（replace） | 查找替换少给 `find` | 参数形状提示 | 中文 + API 文档 |
| 7 | `format must be md or html` | `serve.rs:5586`（report） | `/report` 的 `format` 非 md/html | 枚举值提示 | 中文 + 枚举名保留（机器标识可保留英文） |
| 8 | `insert needs row` | `serve.rs:3668`（`/edit` insert） | 插入行少给 `row` | 参数形状提示 | 中文 + API 文档 |
| 9 | `lang must be en or zh` | `serve.rs:5604`（report） | `/report` 的 `lang` 非 en/zh | 枚举值提示 | 中文 + 保留 en/zh 作为机器标识 |
| 10 | `limit must be positive` | `serve.rs:5750`（pivot 上限） | `limit=0` | 参数形状提示 | 中文 + API 文档 |
| 11 | `nothing to redo` | `serve.rs:3435`（`/journal` redo）、`edit.rs:723` | 没有可重做的操作时点「重做」 | **中英混**：hint 已中文、error 仍英文 | 改中文 error；CLI 与 serve 两处同一句；查前端是否按 error 文案断言 |
| 12 | `nothing to undo` | `serve.rs:3387`（`/journal` undo）、`edit.rs:687` | 没有可撤销的改动时点「撤销」 | 同上 | 同上 |
| 13 | `q is required` | `serve.rs:8804`（search） | 搜索请求没带 `q` | 参数形状提示 | 中文 + API 文档 |
| 14 | `restored the pre-compaction base and journal` | `edit.rs:661` | `edit` 恢复压缩前的底稿+日志 | **不是失败句**，是成功提示；提取器靠关键词把它带进来 | 改成中文成功句，或收窄提取范围（两者都要动，避免清单假装收下成功文案） |
| 15 | `sql is required` | `serve.rs:5091`（order）、`6991`（query） | `/query` `/order` 没带 `sql` | 参数形状提示；SQL 本身是机器语言 | 中文 error，`sql` 作为参数名保留 |
| 16 | `unknown client` | `mcp_config.rs:75` | 命令行写 MCP 配置时客户端名不认识 | **给开发者看的**，不是终端用户句子 | 可保留英文；若保留，在清单里注明「开发者可见」而不是「用户可见」 |
| 17 | `x is required` | `serve.rs:4280`（chart） | 画图少给 `x` | 参数形状提示 | 中文 + 保留 `x` 标识 |
| 18 | `y is required` | `serve.rs:4283`（chart） | 画图少给 `y` | 同上 | 同上 |

## 怎么清（下一层的顺序建议）

先清 **11/12（中英混，用户常点）**，再清 **1/3/4/8/13/15/17/18（参数缺失，一句话的事）**，
最后处理 **14（不是失败句）**与 **16（开发者可见，可能保留）**；每清一条，从清单里删一行——
**清单变短才算还债，清单变长只是记了新账。**
