// The gate reports why a sheet did not pass. The backend writes those lines for the CLI
// (`rows 2 < minimum 100`), and the app shows them verbatim — an inequality sign is not a
// sentence. Translate the three shapes the gate can emit; anything unknown is kept as-is,
// so a new check never disappears from the report.

const SHAPES: { pattern: RegExp; text: (m: RegExpMatchArray) => string }[] = [
  {
    pattern: /rows (\d+) < minimum (\d+)/i,
    text: (m) => `行数不够：现在 ${Number(m[1]).toLocaleString()} 行，要求至少 ${Number(m[2]).toLocaleString()} 行`,
  },
  {
    pattern: /empty (\d+) > maximum (\d+)/i,
    text: (m) => `空值太多：现在 ${Number(m[1]).toLocaleString()} 个，最多允许 ${Number(m[2]).toLocaleString()} 个`,
  },
  {
    pattern: /unique column has duplicates across files/i,
    text: () => "唯一列在多张表之间出现了重复值",
  },
  {
    pattern: /unique column has duplicates/i,
    text: () => "唯一列里出现了重复值",
  },
];

export function gateFailureText(line: string): string {
  for (const shape of SHAPES) {
    const match = line.match(shape.pattern);
    if (match) return shape.text(match);
  }
  return line;
}
