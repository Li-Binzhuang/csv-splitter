// 「看着是数字，其实是文本」——真实导出里最常见、也最伤人的一种脏。
//
// 它不会让任何东西报错：列里既有 `1234.00` 又有 `¥1,234.00` 时，整列就不是数字列，合计直接算不出来；更糟的是只挑干净的那些行
// 求和，得到一个**看起来合理**的小数字。所以体检必须点出来：哪一列、多少格、拿哪个值去找它们。

/** 去掉货币符号、千分位与各种空格之后还能读成数字，而原样读不成。 */
const CURRENCY = /[¥$€£₹₩\u00a0\u2007\u2009\u202f]/g;
const PLAIN = /^-?\d+(\.\d+)?$/;
const THOUSANDS_COMMA = /^-?\d{1,3}(,\d{3})+(\.\d+)?$/; // 1,234.00
const EURO = /^-?\d{1,3}(\.\d{3})+(,\d+)?$/; // 1.234,00

function plainNumber(text: string): boolean {
  const trimmed = text.trim();
  return PLAIN.test(trimmed) || /^-?\.\d+$/.test(trimmed);
}

/**
 * 这个值是不是「像数字的文本」。
 *
 * 判据刻意窄：只有**能确定读成一个数**的才算（货币符号 / 千分位 / 空格 / 欧式小数逗号）。`abc123` 不算——
 * 那只是含数字的文本，不是被格式化的数字，说了只会制造噪音。
 */
export function looksNumericButIsText(value: string): boolean {
  const text = String(value ?? "");
  if (text.trim() === "" || plainNumber(text)) return false;
  const bare = text.replace(CURRENCY, "").replace(/\s+/g, "").trim();
  if (bare === "" || plainNumber(bare)) return bare !== "";
  return THOUSANDS_COMMA.test(bare) || EURO.test(bare);
}

export interface NumberTextColumn {
  column: string;
  /** 这一列里「像数字的文本」的格数。 */
  count: number;
  /** 用来定位的那一个值：出现最多的那种写法。 */
  value: string;
  /** 参与统计的行数（抽样时是样本行数，界面必须说清）。 */
  sampled: number;
}

/** 逐列统计。列名与单元格按位置对应；行比表头宽时多出来的格子不计入任何列。 */
export function numberTextColumns(headers: string[], rows: string[][]): NumberTextColumn[] {
  const counts = headers.map((column) => ({ column, count: 0, values: new Map<string, number>() }));
  for (const row of rows) {
    for (let index = 0; index < headers.length; index += 1) {
      const cell = String(row[index] ?? "");
      if (!looksNumericButIsText(cell)) continue;
      const entry = counts[index];
      entry.count += 1;
      const key = cell.trim();
      entry.values.set(key, (entry.values.get(key) ?? 0) + 1);
    }
  }
  return counts
    .filter((entry) => entry.count > 0)
    .map((entry) => {
      let best = "";
      let times = 0;
      for (const [value, count] of entry.values) {
        if (count > times) {
          best = value;
          times = count;
        }
      }
      return { column: entry.column, count: entry.count, value: best, sampled: rows.length };
    });
}
