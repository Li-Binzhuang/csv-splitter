# 不可逆操作清单（误删 / 覆盖）

问题：哪些操作一旦点了就**拿不回来**，而且事先没人提醒。每条要回答：**删了什么 / 有没有确认 / 提醒里说了能不能恢复。**

方法：先枚举写入型操作（API + 界面），再逐条看确认与恢复路径；能实测的就实测（覆盖、删表、导出失败）。

## 清单与结论

| 操作 | 确认 / 提醒 | 能不能恢复 | 状态 |
|---|---|---|---|
| 删除行 | 有确认卡（`dangerPrompt("delete-row")`），写明「删除会记进日志，可以用「撤销」恢复」 | 可撤销 | 安全 |
| 清除条件格式规则 | 有确认，「只影响显示颜色，数据不动」 | 需重配 | 安全 |
| 清除批注 | 有确认，「批注只存在这台浏览器，清掉后找不回来」——**说清了不可恢复** | 不可 | 安全 |
| 删除视图 | 有确认，「只删这份筛选/排序记录，数据不动」 | 需重配 | 安全 |
| 删除工作表（xlsx） | 面板内二次确认区，「删除只影响派生副本，原始工作簿保持不变」 | 原型不动 | 安全 |
| 编辑写盘（`.journal`） | 立即写盘；基文件从不改写 | 可撤销 | 安全 |
| 导出失败 | 只读目录实测：job `failed`、无残留文件 | — | 安全 |
| **`/copy` 等作业覆盖同名文件** | **改前完全静默**；CLI 会打印 `note: overwriting existing …`，HTTP 作业不会 | **被覆盖的内容找不回** | 已修（`Round 1658`） |
| **`/edit?action=export` 覆盖同名文件** | 同样静默；实测 `out.csv` 原有内容被替换、job `messages` 只有 `1 rows × 2 columns` | 找不回 | 已修（`Round 1659`） |

## 本轮修

`note_overwrite(tx, target)`：作业启动时若目标文件已存在，往 job 的 `messages` 里写一条
**「覆盖了同名文件 existing.csv」**。接进了 `/copy`、`/columns`、`/concat`、`/dedupe` 四条写文件作业。

为什么不是「拒绝覆盖」：CLI 一直是「提示 + 覆盖」，改成拒绝会破坏既有脚本；这里要的是**同样的事说同样的话**，让 API/界面用户也能看见。

实测：

```
POST /copy?path=a.csv&out=existing.csv   # existing.csv 早已存在
→ job state=done，messages: ["覆盖了同名文件 existing.csv"]
```

## 仍未覆盖

1. `/partition` 的目标是**目录**（打包成 tar 或写多个成员），「同名文件」的语义不适用；重复运行会生成新的归档，旧的不受影响。
2. 界面里没有「另存为到已有文件名」的入口——这些作业目前只从 API/CLI 触发，所以本条影响面是脚本用户。

## 复现

```bash
mkdir -p /tmp/u270 && printf 'city,amount\nparis,10\n' > /tmp/u270/a.csv
printf 'IMPORTANT,keepme\nx,1\n' > /tmp/u270/existing.csv
./target/debug/csvx serve --root /tmp/u270 --addr 127.0.0.1:8898 &
curl -s -X POST 'http://127.0.0.1:8898/copy?path=a.csv&out=existing.csv'
curl -s 'http://127.0.0.1:8898/jobs'   # messages 里有「覆盖了同名文件 existing.csv」
```
