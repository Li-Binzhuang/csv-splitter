# 数据丢失风险清单（用户视角）

问题不是「代码有没有 bug」，而是「用户有没有可能在不知情的情况下丢东西」。每条都要回答：
**丢的是什么、有没有提示、能不能复原。**

方法：先读实现（写盘时机、锁、原子性、上限），再用只读目录/并发请求等外部条件实测；结论写成表格。

## 清单与结论

| 风险面 | 实现现状 | 实测 / 结论 | 状态 |
|---|---|---|---|
| **编辑写盘失败** | `append_atomically()` → `Journal::update_locked()`：加锁读 → 追加 → `tmp` 写入 → `rename` 原子替换 | 只读目录下发一次 `set:1:amount:99`：返回 500、**`t.csv` 未变、没有留下半份 journal** | 安全；提示已改人话（见下） |
| **两个客户端同时改同一文件** | `update_locked` 持排他锁，读改写是一步；后写者等待或失败，**不会**「各读一份、各写一份、后者覆盖前者」 | 代码层保证；`journal.save` 注释写明了这种 case | 安全 |
| **撤销栈** | `ops` / `redo` 无深度上限；每次 undo 重写 journal（原子） | 没有「静默丢弃历史」的截断；代价是超长 journal 会变慢，**不丢数据** | 安全（有性能上限风险） |
| **关闭页面时未保存的编辑** | 编辑是**立即写盘**的（transaction），没有「未保存缓冲区」；只有正在输入、尚未提交的草稿留在内存 | `closeguard.ts` 存在，覆盖「有未提交草稿」的离开提醒 | 需验证草稿覆盖面 |
| **导出/转换中途关闭页面** | 后端 job 独立运行，关浏览器不影响；文件写到目标路径 | 分卷续传（`zipdownload` 的 Range 续传）已有 | 安全 |
| **大表编辑后原文件** | 编辑写入 `.journal` 旁挂文件，**基文件从不改写** | `Sheet::apply` 只动 journal；导出时才 materialise | 安全 |
| **写盘失败后的界面状态** | 失败时返回 500，前端 `setPreview(null)` + 提示 | 提示原文曾是 `Permission denied (os error 13)` | 已改为「没有写入权限，这次修改没有保存」 |

## 本轮修的

`describeError` 增加两类写盘拒绝的翻译：

- `Permission denied (os error 13)` →「没有写入权限，这次修改没有保存」+「换一个保存位置，或让这个文件所在的目录可写后再试」
- `No space left on device (os error 28)` →「磁盘空间不足，这次修改没有保存」+「清理一些空间，或换个磁盘保存后再试」

关键在于**说「没有保存」**：用户最怕的是「提示失败但东西没了」还是「提示失败但还在」——先告诉他什么都没改。

## 已关闭的疑点

| 疑点 | 结论 | 证据 |
|---|---|---|
| 未提交的草稿会不会在关标签时静默丢失 | **会丢，已修**：`staged` 现在把 `draft !== null` 也算进去，关标签会问「还有 1 处改动没有提交…」 | 真机：双击 B2 输入不回车 → 点 × → 弹确认框 |
| 导出失败会不会留半个文件 | **不会**：只读目录里 job `failed`，`ls` 只剩源文件 | `Round 1654` |
| 三条关闭路径（取消 / Esc / 点遮罩）行为是否一致 | **一致**：三条都只是 `onClose`，改过的值既不保留也不泄漏；`dialog-backdrop` 全部带 `onClick`（脚本扫出 0 处缺失） | `walk_269.mjs`；`Round 1655` |
| 对话框会不会「改了就生效」导致取消是谎话 | **不会**：`*Dialog*.tsx` 的 `onChange` 没有一处调用父级 setter；已加静态守卫 `dialogs apply on confirm, never from an onChange handler` | `dialogkeys.test.mjs`（2 passed）；`Round 1656` |

## 仍未验证

1. 撤销栈无上限 → 10 万次操作后 undo 的耗时（性能，不是丢数据）。
2. 实时生效的**面板**（设置抽屉、筛选条）没有「取消」按钮，语义上不算对话框——若将来给它们加取消，需要先决定「取消」是否回滚。

## 复现

```bash
mkdir -p /tmp/u266 && printf 'city,amount\nparis,10\n' > /tmp/u266/t.csv
chmod 500 /tmp/u266
./target/debug/csvx serve --root /tmp/u266 --addr 127.0.0.1:8893 &
curl -s -X POST 'http://127.0.0.1:8893/edit?path=t.csv&action=transaction&ops=set:1:amount:99'
chmod 755 /tmp/u266 && cat /tmp/u266/t.csv   # 仍是 paris,10
```
