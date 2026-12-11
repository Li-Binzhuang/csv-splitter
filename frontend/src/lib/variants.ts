// 「同一个值，写法不一样」——前后空格、全角字符、连续空格。
//
// 这类脏最阴的地方是**不报错也不显眼**：分组、去重、VLOOKUP 都把它们当成不同的值，用户看到「paris」和「␠paris」两行，
// 只会以为自己写错了。判定用 NFKC（全角→半角）+ 折叠空白 + 去首尾，不做大小写折叠——大小写是否同一件事该由读者判断。

export interface VariantGroup {
  /** 归一化之后的键。 */
  key: string;
  /** 组里出现过的原始写法（按出现次数从多到少）。 */
  spellings: { value: string; count: number }[];
  /** 组内所有写法的总行数。 */
  total: number;
}

export interface VariantColumn {
  column: string;
  /** 有几种写法其实是同一个值。 */
  spellings: number;
  /** 只差写法、被拆开的总行数。 */
  rows: number;
  /** 最常见的那个原始写法，用来定位。 */
  value: string;
}

/** 归一化：去首尾空白、全角转半角、连续空白折成一个空格。 */
export function normalizeVariant(value: string): string {
  return String(value ?? "")
    .normalize("NFKC")
    .replace(/\s+/g, " ")
    .trim();
}

/** 归一化改变了字面（前后空格、全角、连续空白）——「脏」的那一个。 */
function isDirty(value: string, normalized: string): boolean {
  return value !== "" && normalized !== "" && value !== normalized;
}

/** 逐列找「同一件事的多种写法」。 */
export function variantColumns(headers: string[], rows: string[][]): VariantColumn[] {
  const columns = headers.map((column) => ({
    column,
    groups: new Map<string, { value: string; count: number }[]>(),
  }));
  for (const row of rows) {
    for (let index = 0; index < headers.length; index += 1) {
      const raw = String(row[index] ?? "");
      const key = normalizeVariant(raw);
      if (key === "" || raw === "") continue;
      // 干净的写法也要进组：`paris` 与 ` paris`、`ｐａｒｉｓ` 是「同一件事的三种写法」，
      // 只说「两个脏写法重复」会漏掉最常见的那一个。
      const entry = columns[index];
      const list = entry.groups.get(key) ?? [];
      const existing = list.find((item) => item.value === raw);
      if (existing) existing.count += 1;
      else list.push({ value: raw, count: 1 });
      entry.groups.set(key, list);
    }
  }
  const found: VariantColumn[] = [];
  for (const entry of columns) {
    // 组里必须有「两种以上写法」且**至少一个是被归一化改过的**：单独一个带空格的值只是脏，不是「同一件事被写成两种」。
    const groups = [...entry.groups.entries()]
      .filter(([key, list]) => list.length > 1 && list.some((item) => isDirty(item.value, key)))
      .map(([, list]) => list.sort((a, b) => b.count - a.count));
    if (groups.length === 0) continue;
    const spellings = groups.reduce((sum, list) => sum + list.length, 0);
    const rows = groups.reduce((sum, list) => sum + list.reduce((inner, item) => inner + item.count, 0), 0);
    const commonest = groups
      .flat()
      .sort((a, b) => b.count - a.count)
      .at(0);
    found.push({ column: entry.column, spellings, rows, value: commonest?.value ?? "" });
  }
  return found;
}
