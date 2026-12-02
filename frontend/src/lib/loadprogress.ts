// Opening a 5,000,000-row file takes a moment, and "正在加载这张表…" says the same thing
// at 200 ms and at 20 s. A person needs to know whether it is working or stuck, so the
// sentence moves with the clock and mentions the size once it is known.

export interface LoadingMessage {
  /** What to show right now. */
  text: string;
  /** Past a second and a half, a spinner earns its place. */
  spinning: boolean;
  /** Past ten seconds, offer the honest escape hatch. */
  slow: boolean;
}

export interface LoadingInput {
  /** Milliseconds since the sheet started loading. */
  elapsedMs: number;
  /** Row count once `/sheet` has answered; 0 while it has not. */
  total?: number;
  /** File name, for "正在打开 big.csv…". */
  name?: string;
}

function size(total: number | undefined): string {
  if (!total || total <= 0) return "";
  return `${total.toLocaleString()} 行`;
}

export function loadingMessage(input: LoadingInput): LoadingMessage {
  const ms = Math.max(0, Math.floor(input.elapsedMs));
  const who = input.name ? ` ${input.name}` : "";
  const spinning = ms >= 1500;
  if (ms < 1500) return { text: `正在打开${who}…`, spinning: false, slow: false };
  if (ms < 6000) {
    return { text: `正在打开${who}…已经 ${(ms / 1000).toFixed(1)} 秒`, spinning, slow: false };
  }
  const rows = size(input.total);
  const text =
    rows.length > 0
      ? `还在读${who}（${rows}）：大文件第一次打开会慢一些，读完就会显示`
      : `还在读${who}：大文件第一次打开会慢一些`;
  return { text: `${text}，已 ${Math.round(ms / 1000)} 秒`, spinning, slow: ms >= 10000 };
}

/** The long operations that show a button dimmed and nothing else. */
export type LongOp = "export" | "write" | "gate";

const OP_LEAD: Record<LongOp, string> = {
  export: "正在导出",
  write: "正在写入",
  gate: "正在校验整张表",
};

/**
 * The same clock as `loadingMessage`, for work a button kicked off. A disabled button is
 * not feedback: the user cannot tell "working" from "the click missed".
 */
export function busyMessage(op: LongOp, elapsedMs: number): string {
  const ms = Math.max(0, Math.floor(elapsedMs));
  const lead = OP_LEAD[op];
  if (ms < 1200) return `${lead}…`;
  if (ms < 6000) return `${lead}…已经 ${(ms / 1000).toFixed(1)} 秒`;
  const why =
    op === "gate"
      ? "要扫完整张表"
      : op === "export"
        ? "后端在生成文件，行数越多越久"
        : "后端在写文件，别关页面";
  return `${lead}（${why}），已 ${Math.round(ms / 1000)} 秒`;
}
