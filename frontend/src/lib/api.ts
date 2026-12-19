// Thin client for the `csvx serve` HTTP API. The frontend owns no computation:
// every number it shows comes from the backend (formula/xlsx engines stay there).
import { PATHS } from "./paths.ts";
import { refusalParts } from "./refusal.ts";

export interface SchemaColumn {
  name: string;
  kind?: string;
  [key: string]: unknown;
}

export interface RowsByKeysResponse {
  columns: string[];
  rowKeys: string[];
  /** 1-based logical row numbers for each found key. */
  rowNumbers: number[];
  rows: string[][];
  missing: string[];
}

export interface SchemaResponse {
  columns: SchemaColumn[];
}

export interface RowsResponse {
  start: number;
  count: number;
  requested: number;
  limit: number;
  total: number;
  totalExact?: boolean;
  hasMore?: number | boolean;
  pastEnd?: boolean;
  columns: string[];
  frozenColumns?: string[];
  rows: string[][];
  /** Stable row ids, aligned with `rows` (used by the API, not typed by users). */
  rowKeys?: string[];
  /** Real 0-based file rows of these page rows (only when the page is exact). */
  rowIds?: number[];
  edited?: boolean;
  operations?: number;
}

export interface EditPreview {
  op: string;
  operations: number;
  rows: number;
  rowsAfter: number;
  rowDelta: number;
  affectedRows: number;
  affectedRanges: [number, number][];
  journalBytes: number;
  journalHash: string;
  atomic: boolean;
  wouldApply: boolean;
  applied: number;
}

export interface EditResult {
  applied: number;
  journalHash?: string;
  [key: string]: unknown;
}

export interface JournalOp {
  tag: string;
  description: string;
}

export interface FilterResponse {
  matched: number;
  scanned?: number;
  truncated?: boolean;
  source?: string;
  columns?: string[];
  rows?: string[][];
}

export interface SearchResponse {
  scanned: number;
  matched: number;
  truncated: boolean;
  source: string;
  columns: string[];
  /** Matched row numbers, 1-based like the CLI's row numbers. */
  rows: number[];
  next: number | null;
  partial: boolean;
}

export interface CapabilitiesResponse {
  version: string;
  duckdb: boolean;
  strictParams: boolean;
  engines: string[];
  applyEdits: string[];
  reads: string[];
  writes: string[];
  editActions: string[];
  limits: Record<string, unknown>;
}

export interface PivotResponse {
  columns: string[];
  rows: string[][];
  rowKeys?: unknown;
}

export interface ChartSeries {
  name: string;
  points: (number | null)[];
}

export interface ChartDataResponse {
  type: string;
  rows: number;
  categories: string[];
  series: ChartSeries[];
}

export interface SpecResponse {
  version: string;
  cors: boolean;
  etag: boolean;
  reads: string[];
  writes: string[];
  pathRequired: string[];
  limits: { rowsPerRequest: number; queryRows: number; querySeconds: number };
  params: Record<string, string[]>;
  fields: Record<string, string[]>;
  [key: string]: unknown;
}

export interface OpsResponse {
  version: string;
  operations: {
    name: string;
    effect: string;
    summary: string;
    input: string;
    output: string;
  }[];
  errorCodes: string[];
}

export interface BookResponse {
  root: string;
  sheets: {
    name: string;
    path: string;
    bytes?: number;
    rows?: number | null;
    columns?: number | null;
    edits?: number;
    styled?: boolean;
    indexed?: boolean;
  }[];
  hidden: number;
  total: number;
  truncated: boolean;
  unreadable: { path: string; error: string }[];
}

export interface ValidateResponse {
  rows: number;
  checked: number;
  partial: boolean;
  truncated: boolean;
  ok: boolean;
  violations: { row: number; column: string; rule: string; value: string }[];
  counts: { rule: string; count: number }[];
  columns: string[];
}

export interface StatsResponse {
  columns: import("./stats").ColumnProfile[];
}

export interface SheetMeta {
  path: string;
  /** Encoding the reader detected: `gbk`, `utf-8`, … */
  encoding?: string;
  /** Delimiter character the reader used, e.g. `,` or `\t`. */
  delimiter?: string;
  columns: string[];
  frozenColumns: string[];
  rows: number;
  edited: boolean;
  operations: number;
  /** journal 比底稿还旧：这条编辑记录很可能不属于这张表（12-16 实测的「落单 journal 改错表」）。 */
  journalStale?: boolean;
  /** journal 最后修改时间（unix 秒）与底稿的时间：横幅里的判断依据。 */
  journalMtime?: number;
  baseMtime?: number;
  /** journal 指纹：焦点探针用它判断「这张表在别处被改过没有」（`docs/NIGHT_QUEUE.md`）。 */
  stamp?: string;
  /** 底稿的大小 + mtime 指纹；和 journal stamp 分开，避免改变 /edit 的 CAS 语义。 */
  sourceStamp?: string;
  indexed: boolean;
  [key: string]: unknown;
}

export interface XlsxPreview {
  path: string;
  sheet: string | null;
  sheets: { name: string; state: string }[];
  columns: string[];
  rows: string[][];
  total: number;
  limit: number;
}

export interface GateResponse {
  passed: boolean;
  rows: number;
  empty: number;
  uniqueValues: number;
  uniqueDuplicates: boolean;
  failures: string[];
}

export interface ReportSpec {
  /** Inline report spec such as `summary`, `columns,b` or `quality;summary`. */
  specText: string;
  format?: "md" | "html";
  title?: string;
}

export interface CellResponse {
  row: number;
  column: string;
  value: string;
  key: string;
  total: number;
}

export interface FormulaResult {
  expression: string;
  row: number;
  value: string;
  readonly: boolean;
}

/** Ask the engine to evaluate one expression for a row; the browser never computes. */
export async function evaluateFormula(path: string, expr: string, row: number): Promise<FormulaResult> {
  return request(PATHS.formula, { path, expr, row });
}

export interface JournalResponse {
  path: string;
  stamp: string;
  operations: JournalOp[];
  count: number;
  redo: JournalOp[];
  redoCount: number;
  canUndo: boolean;
  canRedo: boolean;
}

export interface FileEntry {
  path: string;
  name?: string;
  size?: number;
}

export interface FilesResponse {
  files: FileEntry[];
  [key: string]: unknown;
}

export class ApiError extends Error {
  // Plain assignments rather than parameter properties: the pure tests import this
  // module directly with Node's type stripping, which rejects TS-only syntax.
  readonly status: number;

  readonly endpoint: string;

  /** The server's own next step, when it sent one. `errors.ts` prefers it over a status guess. */
  readonly hint: string;

  constructor(message: string, status: number, endpoint: string, hint = "") {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.endpoint = endpoint;
    this.hint = hint;
  }
}

const DEFAULT_BASE = "http://127.0.0.1:8765";

/**
 * The API address this page should talk to.
 *
 * Order: what the user chose, then a build-time override, then the server that served this page (it writes
 * `<meta name="csvx-api" content="http://addr:port">`), then the documented default. The meta tag matters because the same bundle is
 * served by `csvx serve --web` on whatever port it bound, by a static host in tests, and by Vite in development — guessing from
 * `location` would be wrong for two of those. Without it, `csvx serve` on its default 8787 opened a page that called 8765 and said
 * 「连不上本地服务」 while the server was running right there.
 */
export function apiBase(): string {
  const stored = globalThis.localStorage?.getItem("csvx.apiBase");
  const fromEnv = (import.meta as unknown as { env?: Record<string, string> }).env
    ?.VITE_CSVX_API;
  const servedBy = globalThis.document
    ?.querySelector?.('meta[name="csvx-api"]')
    ?.getAttribute("content");
  return (stored || fromEnv || servedBy || DEFAULT_BASE).replace(/\/+$/, "");
}

export function setApiBase(base: string): void {
  globalThis.localStorage?.setItem("csvx.apiBase", base.trim());
}

/**
 * Identical GETs already in flight are answered once.
 *
 * Opening a big sheet asked for `start=0&count=1` twice within two milliseconds — the
 * sheet metadata and the row window each want to know the size — so the browser made two
 * identical requests and the file was read twice. Joining the second call to the first
 * costs nothing and removes a duplicate round trip from the open path.
 *
 * Only GET-ish calls go through here: anything with a body (edits, exports) must not be
 * merged, because two "identical" writes are two writes.
 */
const inFlight = new Map<string, Promise<unknown>>();

function deduped<T>(key: string, run: () => Promise<T>): Promise<T> {
  const running = inFlight.get(key);
  if (running) return running as Promise<T>;
  const started = run().finally(() => {
    inFlight.delete(key);
  });
  inFlight.set(key, started);
  return started;
}

async function request<T>(
  endpoint: string,
  params: Record<string, string | number | boolean | undefined> = {},
  init: RequestInit = {},
): Promise<T> {
  if (init.method === undefined || init.method === "GET") {
    const key = `${endpoint}?${new URLSearchParams(
      Object.entries(params)
        .filter(([, value]) => value !== undefined)
        .map(([key, value]) => [key, String(value)]),
    ).toString()}`;
    return deduped(key, () => perform<T>(endpoint, params, init));
  }
  return perform<T>(endpoint, params, init);
}

async function perform<T>(
  endpoint: string,
  params: Record<string, string | number | boolean | undefined>,
  init: RequestInit,
): Promise<T> {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined) continue;
    query.set(key, String(value));
  }
  // `cell()` already builds its own query string, so appending an unconditional `?` put a
  // stray question mark on the end of the last value: `col=city?`, and the backend answered
  // "column not found". Only add the separator when there is something to add.
  const extra = query.toString();
  const url = extra === "" ? `${apiBase()}${endpoint}` : `${apiBase()}${endpoint}?${extra}`;
  let response: Response;
  try {
    response = await fetch(url, init);
  } catch (error) {
    throw new ApiError(
      `cannot reach csvx serve at ${apiBase()} (${String(error)})`,
      0,
      endpoint,
    );
  }
  const text = await response.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = text;
    }
  }
  if (!response.ok) {
    const message =
      parsed && typeof parsed === "object" && "error" in parsed
        ? String((parsed as { error: unknown }).error)
        : "服务端拒绝了请求，但没有给出可读原因";
    // The refusal bodies pair the sentence with a next step; dropping it forced `errors.ts` to
    // guess one from the status code alone.
    const hint =
      parsed && typeof parsed === "object" && "hint" in parsed
        ? String((parsed as { hint: unknown }).hint)
        : "";
    throw new ApiError(message, response.status, endpoint, hint);
  }
  return parsed as T;
}

const post = { method: "POST" } as const;

export function health(): Promise<{ ok: boolean }> {
  return request(PATHS.health);
}

/** Only present when the page was opened by `csvx app`; a normal serve returns app:false. */
export function appStatus(): Promise<{ app: boolean; folder?: string }> {
  return request(PATHS.appStatus);
}

/** Ask the app server to re-open the folder chooser and launch a second window on the new folder. */
export function switchAppFolder(): Promise<{ ok?: boolean; message?: string; base?: string; folder?: string }> {
  return request(PATHS.appSwitch, {}, post);
}

/** Register this browser page with the app entry, so closing the last tab stops the server. */
export function appPage(action: "open" | "close", id: string): Promise<{ ok?: boolean }> {
  return request(PATHS.appPage, { action, id }, post);
}

/** The beacon URL for `pagehide`: fetch with keepalive is less reliable on a closing tab. */
export function appPageBeaconUrl(action: "open" | "close", id: string): string {
  return `${apiBase()}${PATHS.appPage}?${new URLSearchParams({ action, id }).toString()}`;
}

export function schema(path: string, delim?: string): Promise<SchemaResponse> {
  return request(PATHS.schema, { path, delim });
}

// `/analyze` is the full profile (rows/empty/distinct/numeric/top); `/stats`
// is the cheaper sampled variant and is not what the cards show.
export function spec(): Promise<SpecResponse> {
  return request(PATHS.spec);
}

export function ops(): Promise<OpsResponse> {
  return request(PATHS.ops);
}

export function book(root?: string, max?: number): Promise<BookResponse> {
  return request(PATHS.book, { root, max });
}

export function validate(
  path: string,
  checks: string,
  limit?: number,
): Promise<ValidateResponse> {
  return request(PATHS.validate, { path, checks, limit });
}

export interface SampledNumeric {
  count: number;
  sum: number;
  mean: number;
}

export interface SampledColumn {
  name: string;
  unique: number;
  empty: number;
  sampled: number;
  numeric?: SampledNumeric | null;
  top: [string, number][];
}

export interface SampledStatsResponse {
  columns: SampledColumn[];
}

// The cheap sampled profile: one pass over the first N rows, no per-value scan.
export function stats(path: string, sample = 50_000): Promise<SampledStatsResponse> {
  return request(PATHS.stats, { path, sample });
}

export function analyze(path: string, distinctCap?: number): Promise<StatsResponse> {
  return request(PATHS.analyze, { path, distinctCap });
}

export function sheet(path: string, delim?: string): Promise<SheetMeta> {
  return request(PATHS.sheet, { path, delim });
}

export function rows(options: {
  path: string;
  start: number;
  count: number;
  where?: string;
  whereAny?: string;
  order?: string;
  columns?: string;
  rowIds?: boolean;
  /** Delimiter the user picked; omitted means "let the reader decide". */
  delim?: string;
}): Promise<RowsResponse> {
  return request(PATHS.rows, {
    path: options.path,
    delim: options.delim,
    start: options.start,
    count: options.count,
    where: options.where,
    whereAny: options.whereAny,
    order: options.order,
    columns: options.columns,
    rowIds: options.rowIds ? "1" : undefined,
  });
}

// `keys=` answers "我选的那一行去哪了？" after inserts/deletes.
export function cell(path: string, row: number, column: string): Promise<CellResponse> {
  return request(PATHS.cell, { path, row, col: column });
}

export function rowsByKeys(path: string, keys: string): Promise<RowsByKeysResponse> {
  return request(PATHS.rows, { path, keys });
}

export function filter(
  path: string,
  where: string,
  limit = 10_000,
): Promise<FilterResponse> {
  return request(PATHS.filter, { path, where, limit });
}

export function search(options: {
  path: string;
  q: string;
  columns?: string;
  limit?: number;
}): Promise<SearchResponse> {
  return request(PATHS.search, {
    path: options.path,
    q: options.q,
    columns: options.columns,
    limit: options.limit ?? 5_000,
  });
}

// The backend converts the workbook with its own importer; this panel only shows
// the window it returns. No xlsx parsing happens in the browser.
export function xlsxPreview(options: {
  path: string;
  sheet?: string;
  limit?: number;
}): Promise<XlsxPreview> {
  return request(PATHS.xlsx, {
    path: options.path,
    sheet: options.sheet,
    limit: options.limit ?? 50,
  });
}

export function splitColumn(options: {
  path: string;
  column: string;
  by: string;
  into: string;
}): Promise<{ op: string; description: string; operations: number }> {
  return request(
    "/edit",
    {
      path: options.path,
      action: "split-column",
      col: options.column,
      by: options.by,
      into: options.into,
    },
    post,
  );
}

// Join source columns onto this sheet by a key, written to a derived file.
/** 单张转码到一个新文件（批量转换逐张调用它）。 */
export function startConvert(options: {
  path: string;
  out: string;
  from?: string;
  to?: string;
}): Promise<{ job: string }> {
  // 写盘类接口在路由表里都是 **POST**（GET 只会得到 unknown endpoint）；
  // 我第一版漏了 method，界面上二十张表全报「unknown endpoint」。
  return request(
    "/convert",
    {
      path: options.path,
      out: options.out,
      from: options.from ?? "auto",
      to: options.to ?? "utf-8",
      // 目标目录是一层新目录（批量转码的默认行为），让后端建出来。
      mkdir: "1",
    },
    post,
  );
}

export function startLookup(options: {
  path: string;
  key: string;
  from: string;
  refKey: string;
  get: string[];
  out: string;
}): Promise<{ job: string }> {
  return request(
    "/lookup",
    {
      path: options.path,
      key: options.key,
      from: options.from,
      refKey: options.refKey,
      get: options.get.join(","),
      out: options.out,
    },
    post,
  );
}

export function concatFiles(options: {
  paths: string[];
  out: string;
}): Promise<{ job: string }> {
  return request(PATHS.concat, { paths: options.paths.join(","), out: options.out }, post);
}

// Partition writes a tar archive of one CSV per key value (format=none).
/** 拆→合→逐字节比对：与 CLI `csvx verify` 同一套证明，导出对话框的可选后置动作。 */
export function verifyFile(path: string, splits = 5): Promise<{ job: string }> {
  return request("/verify", { path, splits }, post);
}

/** 从归档拼回：与 CLI `csvx merge` 同一个作业；`overwrite` 是界面「替换已有文件」的动作。 */
export function mergeArchive(options: {
  path: string;
  out: string;
  overwrite?: boolean;
}): Promise<{ job: string }> {
  return request(
    "/merge",
    { path: options.path, out: options.out, ...(options.overwrite ? { overwrite: 1 } : {}) },
    post,
  );
}

/** 按块数切分：与 CLI `csvx split` 同一个作业；`overwrite` 是界面「替换已有归档」的动作。 */
export function startSplit(options: {
  path: string;
  out: string;
  splits: number;
  // 后端口令接受这六种；类型放宽到与 SPLIT_FORMATS 一致，界面新增格式不必再改这里。
  format: "none" | "gz" | "zst" | "bz2" | "xz" | "zip";
  level: number;
  /** 按大小拆分时给字节预算；给了它，块数不再决定分卷数。 */
  size?: number;
  overwrite?: boolean;
}): Promise<{ job: string }> {
  return request(
    "/split",
    {
      path: options.path,
      out: options.out,
      splits: options.splits,
      format: options.format,
      level: options.level,
      ...(options.size ? { size: options.size } : {}),
      ...(options.overwrite ? { overwrite: 1 } : {}),
    },
    post,
  );
}

export function startPartition(options: {
  path: string;
  by: string;
  out: string;
}): Promise<{ job: string }> {
  return request(
    "/partition",
    { path: options.path, by: options.by, out: options.out, format: "none" },
    post,
  );
}

export function startDedupe(options: {
  path: string;
  out: string;
  by: string;
}): Promise<{ job: string }> {
  return request(
    "/dedupe",
    { path: options.path, out: options.out, by: options.by, "apply-edits": 1 },
    post,
  );
}

export interface ReplaceSample {
  row: number;
  column: string;
  after: string;
}

export interface ReplaceResponse {
  op: string;
  changed: number;
  scanned: number;
  truncated: boolean;
  preview?: ReplaceSample[];
  undo?: string;
}

// Find/replace is computed by the backend: preview first, then one journal block
// (one undo reverts the whole batch).
export function replaceCells(options: {
  path: string;
  find: string;
  value: string;
  columns?: string;
  caseSensitive?: boolean;
  exact?: boolean;
  preview?: boolean;
  max?: number;
}): Promise<ReplaceResponse> {
  return request(
    "/replace",
    {
      path: options.path,
      find: options.find,
      value: options.value,
      columns: options.columns,
      case: options.caseSensitive ? "1" : undefined,
      exact: options.exact ? "1" : undefined,
      preview: options.preview ? "1" : undefined,
      max: options.max,
    },
    post,
  );
}

export interface XlsxEditResponse {
  path: string;
  action: string;
  sheets: { name: string; state: string }[];
}

// Sheet add/rename/delete writes a derived workbook copy, never the original.
export function xlsxEdit(options: {
  path: string;
  action: "add" | "rename" | "delete";
  sheet?: string;
  value?: string;
}): Promise<XlsxEditResponse> {
  return request(
    "/xlsx",
    {
      path: options.path,
      action: options.action,
      sheet: options.sheet,
      value: options.value,
    },
    post,
  );
}

// The backend runs the filter and writes the CSV text; the browser only saves it.
export function exportUrl(
  path: string,
  options: {
    where?: string;
    whereAny?: string;
    order?: string;
    columns?: string;
    limit?: number;
    /** Skip this many rows first: one volume of a split export. */
    start?: number;
    format?: "csv" | "tsv" | "xlsx" | "json" | "ndjson";
    /** Write the file in this encoding (e.g. `gbk` for Chinese Excel). */
    encoding?: string;
  } = {},
): string {
  const query = new URLSearchParams({ path });
  if (options.where) query.set("where", options.where);
  if (options.whereAny) query.set("whereAny", options.whereAny);
  if (options.order) query.set("order", options.order);
  if (options.columns) query.set("columns", options.columns);
  if (options.limit) query.set("limit", String(options.limit));
  if (options.start) query.set("start", String(options.start));
  if (options.format && options.format !== "csv") query.set("format", options.format);
  if (options.encoding) query.set("encoding", options.encoding);
  // Export what the user sees. A new serve applies edits on its own, but an older
  // binary only does so when asked — and asking is harmless on either.
  query.set("apply-edits", "1");
  return `${apiBase()}/export?${query.toString()}`;
}

export async function exportPreview(
  path: string,
  options: { where?: string; limit?: number } = {},
): Promise<Record<string, string>[]> {
  return request(PATHS.export, {
    path,
    format: "json",
    where: options.where,
    limit: options.limit,
  });
}

export function fileUrl(path: string): string {
  return `${apiBase()}/download?${new URLSearchParams({ path }).toString()}`;
}

export function capabilities(): Promise<CapabilitiesResponse> {
  return request(PATHS.capabilities);
}

export function groupBy(options: {
  path: string;
  by: string;
  agg: string;
  maxGroups?: number;
  order?: string;
  desc?: boolean;
}): Promise<PivotResponse> {
  return request(PATHS.groupby, {
    path: options.path,
    by: options.by,
    agg: options.agg,
    maxGroups: options.maxGroups,
    order: options.order,
    desc: options.desc ? "1" : undefined,
  });
}

export function pivot(options: {
  path: string;
  rows: string;
  values: string;
  cols?: string;
}): Promise<PivotResponse> {
  return request(PATHS.pivot, {
    path: options.path,
    rows: options.rows,
    values: options.values,
    cols: options.cols,
  });
}

export function chartData(options: {
  path: string;
  x: string;
  y: string;
  type?: string;
}): Promise<ChartDataResponse> {
  return request(PATHS.chart, {
    path: options.path,
    x: options.x,
    y: options.y,
    type: options.type,
  });
}

export function gate(options: {
  path: string;
  minRows?: number;
  maxEmpty?: number;
  unique?: string;
}): Promise<GateResponse> {
  return request(PATHS.gate, {
    path: options.path,
    minRows: options.minRows,
    maxEmpty: options.maxEmpty,
    unique: options.unique,
  });
}

// Reports are rendered by the backend (the same `csvx report` writer). The page
// hands the browser a URL instead of reimplementing the layout locally.
export interface QueryResponse {
  columns: string[];
  rows: string[][];
  truncated: boolean;
  limit: number;
  requestedLimit?: number;
}

// Arbitrary read-only SQL over the sheet; the backend engine executes it.
export function querySql(path: string, sql: string, limit = 10_000): Promise<QueryResponse> {
  return request(PATHS.query, { path, sql, limit });
}

export function reportUrl(path: string, spec: ReportSpec, lang = "zh"): string {
  const query = new URLSearchParams({
    path,
    specText: spec.specText,
    format: spec.format ?? "html",
    // The interface is Chinese, so the report's furniture is too: `lang=zh` translates the title and
    // section headings on the backend, where the strings live. Values and column names stay as they
    // are in the file — renaming data would make the report disagree with its source.
    lang,
  });
  if (spec.title) query.set("title", spec.title);
  return `${apiBase()}/report?${query.toString()}`;
}

/**
 * Write the sample sheet into the served folder and return its name.
 *
 * The empty first screen needs one thing to click: without this the only way forward was to find a CSV on disk before the
 * product could show anything. The server uses the same generator as `csvx demo`, so the sheet a first-run user sees is the
 * one the documentation quotes.
 */
export function createSample(): Promise<{ ok: boolean; path: string; created: boolean; rows?: number }> {
  return request(PATHS.demo, {});
}

/** 丢弃这张表的编辑记录（不可逆）。只在界面确认「这条记录不属于这张表」时才调。 */
export function discardJournal(path: string): Promise<{ path: string; discarded: number }> {
  return request("/journal-discard", { path }, post);
}

export function footprint(dir: string): Promise<{
  dir: string;
  total: number;
  count: number;
  truncated: boolean;
  files: { path: string; bytes: number; modified: number }[];
}> {
  return request("/footprint", { dir });
}

export function listFiles(
  dir: string,
  limit = 200,
  ext = "csv,tsv,ndjson,xlsx",
): Promise<FilesResponse> {
  return request(PATHS.listFiles, { dir, ext, limit });
}

// Preview and apply share one ops payload so the preview cannot describe a
// different edit than the one that lands in the journal.
// Compare-and-set single-cell write: the backend refuses with 409 when the cell
// no longer holds `expect`, and nothing reaches the journal.
export function setCellWithExpect(options: {
  path: string;
  row: number;
  column: string;
  value: string;
  expect: string;
}): Promise<EditResult> {
  return request(
    "/edit",
    {
      path: options.path,
      action: "set",
      row: options.row + 1,
      col: options.column,
      value: options.value,
      expect: options.expect,
    },
    post,
  );
}

export function previewEdit(path: string, ops: string): Promise<EditPreview> {
  return request(PATHS.edit, { path, action: "transaction", ops, preview: 1 }, post);
}

/** 改列名 / 删列：结构操作写进同一份 journal，所以与单元格编辑共用同一条撤销路径。 */
export function renameColumn(path: string, from: string, to: string): Promise<EditResult> {
  return request(PATHS.edit, { path, action: "rename", from, to }, post);
}

export function dropColumn(path: string, name: string): Promise<EditResult> {
  return request(PATHS.edit, { path, action: "drop", name }, post);
}

/** 撤销一步（一个事务块算一步）。与命令行共用同一份 journal。 */
export function undoEdit(path: string): Promise<EditResult> {
  return request(PATHS.edit, { path, action: "undo" }, post);
}

export function applyTransaction(path: string, ops: string): Promise<EditResult> {
  return request(PATHS.edit, { path, action: "transaction", ops }, post);
}

export function applyEdit(path: string, ops: string): Promise<EditResult> {
  return request(PATHS.edit, { path, action: "transaction", ops }, post);
}

export interface JobResponse {
  id: string;
  kind: string;
  state: string;
  phase: string;
  fraction: number;
  elapsed: number;
  output?: string | null;
  error?: string | null;
  messages?: string[];
}

export function startParquet(path: string): Promise<{ job: string }> {
  return request(PATHS.parquet, { path }, post);
}

export function job(id: string): Promise<JobResponse> {
  return request(PATHS.job, { id });
}

export function addFormulaColumn(
  path: string,
  name: string,
  expression: string,
): Promise<EditResult> {
  return request(PATHS.edit, { path, action: "formula", name, value: expression }, post);
}

export function undo(path: string): Promise<EditResult> {
  return request(PATHS.edit, { path, action: "undo" }, post);
}

export function redo(path: string): Promise<EditResult> {
  return request(PATHS.edit, { path, action: "redo" }, post);
}

export function journal(path: string): Promise<JournalResponse> {
  return request(PATHS.journal, { path });
}

// `/edit` addresses rows one-based and columns by name (see
// crates/core/src/workbook/transaction.rs), while the `/rows` window is zero-based,
// so callers pass the table index and the header name; we translate here.
export function setCellOps(tableRow: number, columnName: string, value: string): string | null {
  // Operations are joined with `;`, so a value containing one would arrive as a second
  // operation — a cell changed that the reader never edited. The paste, replace and range
  // paths all refuse this; the single-cell path is the last one to join them.
  if (value.includes(";") || /[\r\n]/.test(value)) return null;
  return `set:${tableRow + 1}:${columnName}:${value}`;
}

/** Why a value cannot be written, in the words the notice uses. */
export const UNWRITABLE_VALUE =
  "这个值含有分号或换行，事务格式无法表达：把它拆成两次写入，或先去掉分号与换行";

/** The sentence to show when an export is refused before a file is written. */
export function exportRefusalText(status: number, body: string): string | null {
  // Every refusal is worth reading, not just 422: a deleted sheet answers 400 with a good
  // sentence ("no such file inside the served directory"), and the old code turned that into
  // "HTTP 400" — the one thing a reader cannot act on.
  if (status < 400) return null;
  const parts = refusalParts(status, body);
  if (parts.parsed) {
    return parts.hint ? `${parts.message}——${parts.hint}` : parts.message;
  }
  if (status === 422) {
    return "这个编码写不出表里的某些字符：换一个编码（如 UTF-8）再导出。";
  }
  return null;
}
