# 这个产品凭什么收钱（2026-12-18 10:20 判断）

1. **替谁省掉了什么**：一个要把 **5,000,000 行、74 MB 的 CSV** 按 `amount>500` 筛成文件的人——**原来**只能写 6 行 Python `csv` 脚本，实测 **1.37 s** 跑完；**现在**用 csvx 的同一个 filter 引擎 **0.61 s** 跑完；**差 Z = 0.76 s**（同一台机器、同一输入、输出都是 **2,495,000 行**；测量时间 2026-12-18，命令与原始日志就在本文末尾）。写脚本本身的时间没有实测，**不计入 Z**。
2. **Excel 或一段 Python 脚本能不能做到**：Excel **不能**——工作表上限 **1,048,576 行**，5,000,000 行的文件打不开，**0 步可达**；Python **能**——**6 行**标准库 `csv` 循环、无需装第三方包，同一文件实测 **1.37 s**。
3. **结论**：**此刻没有可卖的东西**——Python 已经能做，1.37 s 对 0.61 s 的 **0.76 s** 差距不构成付费理由；能卖的只有「不写那 6 行脚本、不装 Python」的便利，而**这不是只有我们有的能力**。

## 复现（第 1 条的 Z 出自这里）

数据是 2026-12-18 在本机生成的 `/tmp/idxui/huge.csv`：表头 `id,city,amount`，5,000,000 行，74 MB：

```bash
python3 - <<'PY'
with open('/tmp/idxui/huge.csv','w') as f:
    f.write('id,city,amount\n')
    for i in range(5_000_000):
        f.write(f'{i},C{i%50},{i%1000}\n')
PY
```

```bash
# csvx（debug binary，与界面共用 filter 引擎）
/usr/bin/time -p ./target/debug/csvx filter /tmp/idxui/huge.csv \
  --where 'amount>500' -o /tmp/idxui/csvx_filtered.csv
# real 0.61s，2,495,000 of 5,000,000 rows matched，38,870,626 bytes

# Python 标准库，6 行
python3 - <<'PY'
import csv, time
src='/tmp/idxui/huge.csv'; out='/tmp/idxui/py_filtered.csv'
t=time.perf_counter()
with open(src, newline='') as f, open(out, 'w', newline='') as g:
    r=csv.reader(f); w=csv.writer(g); h=next(r); w.writerow(h); idx=h.index('amount')
    for row in r:
        if int(row[idx]) > 500:
            w.writerow(row)
print('python csv filter: %.2f s' % (time.perf_counter()-t))
PY
# python csv filter: 1.37 s，2,495,000 行，41,365,627 bytes（与 csvx 行数一致）
```

**这不是 benchmark 套件**：只证明这两个数字，不证明 100 GB 或压缩输入上的差距；那些在 `docs/CAPABILITIES.md` 另有测量，本文不引用它们来支撑第 1 条。

## 要变成可卖的，唯一那一步

**唯一能力：双击即用的本地工作台** —— 一个安装包自带 `csvx` 服务，自动选端口、打开就让你选目录，看到表格；**全程没有终端、没有 Python、没有路径参数**。

**为什么是这一条**：会写 Python 的人在五分钟内写出那 6 行脚本，我们永远赢不了他；不会写 Python 的人今天卡在**第一步**——他没有能力启动一个 CLI 服务（`docs/QUICKSTART_AGENT.md` 的外人走查里，第一件不知道的就是 `csvx` 从哪来、serve 怎么起）。**筛选慢 0.76 秒不是问题，「我根本打不开这个产品」才是。**

**自我否证（包括被否掉的候选，以后别再重提）**：
- **更快筛选**：否。Python 1.37 s 对 0.61 s，对非程序员是秒级差异；会写的人不需要，不会写的人不会为 0.76 s 付费。
- **自由 SQL / 自然语言输入框**：否。违反零代码原则；不会写的人仍要学语法，会写的人有 pandas/DuckDB。
- **界面内拆合 + 逐字节校验**：否。Python 6–10 行能做；非程序员一年用不到一次，不是付费点。
- **网页版**：否。数据要离开本机，已有竞品；我们没有任何上传理由。
- **「双击安装」这一条自己的否证**：会 Python 的人五分钟自己解决且不会买；不会 Python 的人今天有一个低成本替代——**求同事帮一次**，或买一个现成的 CSV 桌面工具。**所以如果任务是「一次性、且文件可以发给别人」，这一条也应被否掉。** 它只在**重复发生 + 数据不能外发/不能上传**时成立；这两个条件不同时成立，就不要做安装包，回去找别的能力。

**可观察的「可卖了」现象**：一个明确不会 Python 的运营/财务，在**没有我们陪同、也没有把文件发给别人**的条件下，用安装包在 **15 分钟内**完成一次 **500 万行筛选并导出**；**一周后拿到一份新文件，自己再打开做第二次**；随后由他或公司**实际付款买下至少一个许可**——不是问卷里的「愿不愿意」，是付款记录。

## 15 分钟判据的实测（2026-12-18）

一次 500 万行、`amount>500` 的完整导出：**11 次点击 + 3 个字符（`500`）**，不填文件名；25 个 `huge-partN.csv` 全部落地（2,495,025 行含表头）。
但**最快单文件路径只写 100,000 行**；完整数据要从「文件」二级菜单进 `分卷导出…`。步骤与证据见 `docs/APP_ENTRY.md` 的「一次 5,000,000 行筛选并导出」。
