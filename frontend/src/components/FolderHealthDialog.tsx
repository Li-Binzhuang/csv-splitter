// 目录级体检：一个目录里十几张表，一次看完「先处理哪三张」。
//
// 复用单表体检的全部判定（ragged / 空值 / 像数字的文本 / 写法不一致 / 重复），所以两处口径永远一致：
// 这里只是把每张表的结果排个序，一行一条。

import { useEffect, useRef, useState } from "react";
import { analyze, listFiles, rows, sheet } from "../lib/api";
import { healthFindings } from "../lib/health";
import { numberTextColumns } from "../lib/numbertext";
import { variantColumns } from "../lib/variants";
import { folderSummary, firstThree, healthLayout, rankSheets, verdictLabel, type SheetHealth } from "../lib/folderhealth";
import {
  batchDirName,
  batchSummary,
  batchTargets,
  batchFailureReason,
  batchStopSentence,
  editedWarning,
  keptNote,
  unreadableReason,
  type BatchResult,
} from "../lib/batchconvert";
import { job, startConvert } from "../lib/api";
import { formatError } from "../lib/errors";
import { DialogKeys } from "./DialogKeys";

export function FolderHealthDialog({
  dir,
  onClose,
  onOpenSheet,
}: {
  dir: string;
  onClose: () => void;
  onOpenSheet: (path: string) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [sheets, setSheets] = useState<SheetHealth[] | null>(null);
  const [status, setStatus] = useState("");
  // 批量转换：只看「有问题的那几张」默认勾上，用户可以改。
  const [checked, setChecked] = useState<string[]>([]);
  const [results, setResults] = useState<BatchResult[] | null>(null);
  // A rescan does not re-run the batch; keeping the old list without saying so reads as
  // "these are the new results". Label it instead of deleting it: the files it wrote are
  // still on disk, and the list is the only record of where they went.
  const [resultsStale, setResultsStale] = useState(false);
  // 看不了的表也要说出来：悄悄从列表里消失，比报错更糟。
  const [unreadable, setUnreadable] = useState<{ path: string; reason: string }[]>([]);
  const [converting, setConverting] = useState(false);
  /** 用户在半路按了「停下来」：结果里要说清「已转好的可以保留」（O45）。 */
  const [stoppedAt, setStoppedAt] = useState<{ converted: number; skipped: number } | null>(null);
  /** 这批里有几张带未落盘的编辑：转换只搬原文件，必须说出来（12-15 实测会静默丢编辑）。 */
  const [editedCount, setEditedCount] = useState(0);
  const [encoding, setEncoding] = useState("auto");
  // 停止用 ref 而不是 state：`runBatch` 是启动那一刻的闭包，循环里读 `stopRequested` 读到的永远是
  // **启动时的旧值**，于是「停下来」按了也没用（实测：200 张小表全转完才停）。ref 才是「现在」。
  const stopRef = useRef(false);
  const [resultDir, setResultDir] = useState("");

  const scan = async () => {
    setBusy(true);
    setError("");
    setSheets(null);
    if (results && results.length > 0) setResultsStale(true);
    try {
      const listing = await listFiles(dir);
      const paths = listing.files.map((file) => file.path).filter((path) => /\.csv$/i.test(path));
      setStatus(`正在看 ${paths.length} 张表…`);
      const collected: SheetHealth[] = [];
      const skipped: { path: string; reason: string }[] = [];
      setUnreadable([]);
      for (const path of paths) {
        try {
          const profile = await analyze(path);
          const sample = await rows({ path, start: 0, count: 200 });
          const columns = profile.columns.map((column) => ({
            name: column.name,
            rows: column.rows,
            ragged: column.ragged,
            empty: column.empty,
            nonEmpty: column.nonEmpty,
            distinct: column.distinct,
            numeric: null,
            top: column.top,
          }));
          // 采样出的两类问题（像数字的文本、写法不一致）跟着同一批行列一起算。
          const findings = healthFindings(
            columns,
            numberTextColumns(sample.columns, sample.rows),
            variantColumns(sample.columns, sample.rows),
          );
          collected.push({ path, rows: profile.columns[0]?.rows ?? 0, findings });
          // 每看完一张就先显示一张：20 张表里有大文件时，等全部算完会像卡住。
          setSheets([...collected]);
        } catch (problem) {
          // 单张表读失败不该毁掉整次扫描，但**不能悄悄跳过**：说出来，还允许它参与批量转换。
          skipped.push({ path, reason: unreadableReason(String((problem as Error)?.message ?? problem)) });
          setUnreadable([...skipped]);
        }
        setStatus(`已看 ${collected.length} / ${paths.length} 张…`);
      }
      setSheets(collected);
      setStatus("");
      // 勾选必须跟着新列表走：重扫前勾了、重扫前删掉的文件不该还在「批量转成 UTF-8（N 张）」里
      // （12-16 实测：`setChecked((current) => current)` 是个空操作，删除后计数还留着它）。
      const available = new Set(collected.map((sheet) => sheet.path));
      setChecked((current) => current.filter((path) => available.has(path)));
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };


  // 批量转换：一张一张走后端 /convert（一次一张，失败不影响其他），结果逐条留下。
  const runBatch = async (explicit?: string[]) => {
    // 每次跑都用一个**新的**目录名：复用扫描时算好的那串会让第二次转换和第一次撞名（O46）。
    runCount.current += 1;
    const runDir = batchDirName(new Date(), runCount.current);
    setResultDir(runDir);
    const targets = batchTargets(explicit ?? checked, runDir);
    const collected: BatchResult[] = [];
    setConverting(true);
    stopRef.current = false;
    setStoppedAt(null);
    setEditedCount(0);
    setResults([]);
    setResultsStale(false);
    for (const [index, task] of targets.entries()) {
      if (stopRef.current) {
        const converted = collected.filter((result) => result.ok).length;
        // 「没转的」= 总数 − 已成功数：当前这一张已经算在 collected 里（状态是「已取消」），
        // 用 index 算会少报一张（实测 8 张里 4 成 1 取消，原来只说「剩下 3 张」）。
        setStoppedAt({ converted, skipped: targets.length - converted });
        break;
      }
      if (task.blocked) {
        collected.push({ path: task.path, out: task.out, ok: false, message: task.blocked });
        setResults([...collected]);
        continue;
      }
      setStatus(`正在转 ${index + 1} / ${targets.length}：${task.path}`);
      try {
        const started = await startConvert({ path: task.path, out: task.out, from: encoding, to: "utf-8" });
        let state = await job(started.job);
        for (let attempt = 0; attempt < 600 && state.state !== "done"; attempt += 1) {
          if (state.state === "error" || state.error) break;
          await new Promise((resolve) => setTimeout(resolve, 300));
          if (stopRef.current) break;
          state = await job(started.job);
        }
        if (state.state === "error" || state.error) {
          collected.push({ path: task.path, out: task.out, ok: false, message: batchFailureReason(state.error ?? "") });
        } else if (state.state !== "done") {
          collected.push({ path: task.path, out: task.out, ok: false, message: "已取消" });
        } else {
          collected.push({ path: task.path, out: task.out, ok: true, message: `已写到 ${task.out}` });
        }
      } catch (problem) {
        const detail = String((problem as Error)?.message ?? problem);
        collected.push({ path: task.path, out: task.out, ok: false, message: batchFailureReason(detail) });
      }
      setResults([...collected]);
    }
    // 转换只搬原文件：先问一遍这批里哪些表还有 journal 里的编辑，好在结果里说清楚。
    void (async () => {
      const flags = await Promise.all(
        targets.map(async (task) => {
          try {
            const meta = await sheet(task.path);
            return meta.edited ? 1 : 0 as number;
          } catch {
            return 0;
          }
        }),
      );
      setEditedCount(flags.reduce<number>((sum, flag) => sum + flag, 0));
    })();
    setStatus("");
    setConverting(false);
  };

  // 打开就开始看：用户点「目录体检」的意思就是「看一遍」，再让他点一次「开始看」是多出来的。
  const runCount = useRef(0);
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void scan();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const ranked = rankSheets(sheets ?? []);
  const top = firstThree(ranked);
  // 读不出来的表不能跟着「读出来的表」一起隐藏：整目录 UTF-16 时读出来 0 张，最该转码的几张反而消失。
  const layout = healthLayout(sheets, unreadable.length);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section
        className="dialog folder-health-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="folder-health-title"
        onClick={(event) => event.stopPropagation()}
      >
        <DialogKeys onClose={onClose} />
        <h2 id="folder-health-title">目录体检</h2>
        <p className="hint">把「{dir}」里的表一次看完，按脏的程度排序；点一行进入那张表。</p>
        {layout.start ? (
          <button className="primary" disabled={busy} onClick={() => void scan()}>
            {busy ? status || "正在看…" : layout.startLabel}
          </button>
        ) : null}
        {layout.emptyNote ? <p className="hint">{layout.emptyNote}</p> : null}
        {layout.table ? (
          <>
            <p className="hint folder-health-summary">
              {folderSummary(ranked)}
              {top.length > 0 ? `；先看：${top.join("、")}` : ""}
            </p>
            <table className="book-table folder-health-table">
              <thead>
                <tr>
                  <th>转</th>
                  <th>表</th>
                  <th>行数</th>
                  <th>判定</th>
                  <th>最要紧的一条</th>
                </tr>
              </thead>
              <tbody>
                {ranked.map((sheet) => (
                  <tr key={sheet.path} data-verdict={sheet.verdict}>
                    <td>
                      <input
                        type="checkbox"
                        aria-label={`转换 ${sheet.path}`}
                        checked={checked.includes(sheet.path)}
                        onChange={(event) =>
                          setChecked((current) =>
                            event.target.checked ? [...current, sheet.path] : current.filter((path) => path !== sheet.path),
                          )
                        }
                      />
                    </td>
                    <td>
                      <button className="link-button" onClick={() => onOpenSheet(sheet.path)}>
                        {sheet.path}
                      </button>
                    </td>
                    <td>{sheet.rows.toLocaleString()}</td>
                    <td>{verdictLabel(sheet.verdict)}</td>
                    <td className="hint">{sheet.worst[0] ?? "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {busy ? <p className="hint">{status}</p> : null}
          </>
        ) : null}
        {layout.unreadable ? (
          <div className="folder-health-unreadable">
            <p className="hint">
              {unreadable.length} 张表体检看不了（不是不存在，只是读不出列信息）：{" "}
            </p>
            <ul>
              {unreadable.map((entry) => (
                <li key={entry.path}>
                  {/* 体检看不了 ≠ 不能转：勾上照样进批量转换。 */}
                  <input
                    type="checkbox"
                    aria-label={`转换 ${entry.path}`}
                    checked={checked.includes(entry.path)}
                    onChange={(event) =>
                      setChecked((current) =>
                        event.target.checked ? [...current, entry.path] : current.filter((path) => path !== entry.path),
                      )
                    }
                  />{" "}
                  {entry.path} — {entry.reason}
                </li>
              ))}
            </ul>
          </div>
        ) : null}
        {layout.table || layout.unreadable ? (
          <>
            <div className="folder-health-batch">
              <label className="hint">
                源编码
                <select value={encoding} onChange={(event) => setEncoding(event.target.value)}>
                  <option value="auto">自动识别</option>
                  <option value="gbk">GBK</option>
                  <option value="utf-16le">UTF-16LE（Windows 记事本另存的那种）</option>
                </select>
              </label>
              <button
                disabled={ranked.length === 0}
                onClick={() => setChecked(ranked.filter((sheet) => sheet.verdict !== "clean").map((sheet) => sheet.path))}
              >
                选中要处理的
              </button>
              <button
                disabled={converting || ranked.length === 0}
                onClick={() => {
                  const all = [...ranked.map((sheet) => sheet.path), ...unreadable.map((entry) => entry.path)];
                  setChecked(all);
                  // 指定这一批，不依赖 setState 之后的值。
                  void runBatch(all);
                }}
              title="把目录里所有表都转成 UTF-8，写到新目录"
              className="single-click-all"
            >
              全部转成 UTF-8（{ranked.length + unreadable.length} 张）
            </button>
              <button
                className="primary"
                disabled={converting || checked.length === 0}
                onClick={() => void runBatch()}
              >
                {converting ? "转换中…" : `批量转成 UTF-8（${checked.length} 张）`}
              </button>
              {converting ? (
                <button onClick={() => { stopRef.current = true; }}>停下来</button>
              ) : null}
            </div>
            {results && results.length > 0 ? (
              <>
                {editedWarning(editedCount, results.length) ? (
                  <p className="hint folder-health-edited-warning" role="alert">
                    {editedWarning(editedCount, results.length)}
                  </p>
                ) : null}
                <p className="hint" role="status">
                  {resultsStale ? `上一次的结果（目录 ${dir}）：` : ""}
                  {stoppedAt
                    ? batchStopSentence(stoppedAt.converted, stoppedAt.skipped, resultDir)
                    : `${batchSummary(results)} · 新目录 ${resultDir}/（原文件不动）`}
                </p>
                {resultsStale ? (
                  <p className="hint">
                    这些是上一次批量转换写出的文件，不是这次「重新看一遍」的新结果；要重新转换，请再点上面的转换按钮。
                  </p>
                ) : null}
                <ul className="folder-health-results">
                  {results.map((result) => (
                    <li key={result.out} data-ok={result.ok}>
                      {result.ok ? "✅" : "❌"} {result.path} — {result.message}
                      {result.ok ? keptNote(stoppedAt !== null) : ""}
                    </li>
                  ))}
                </ul>
              </>
            ) : null}
            {/* 全对话框的重扫按钮只有这一个：顶部那个在有表时已经收起来了（O48）。 */}
            <button onClick={() => void scan()} disabled={busy}>
              重新看一遍
            </button>
          </>
        ) : null}
        {error ? <div className="error">{error}</div> : null}
        <div className="dialog-actions">
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
