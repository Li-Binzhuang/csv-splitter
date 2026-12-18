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
