import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { exportDoneLabel } from "../lib/exportpreview";
import { verifyResultLine } from "../lib/exportverify";
import { exportRefusalText, job, verifyFile } from "../lib/api";
import { formatError } from "../lib/errors";
import { filenameFromDisposition } from "../lib/zipdownload";
import { columnsParam, normalizePick, pickLabel, pickAll } from "../lib/exportcolumns";
import { exportCaption, filteredExportUrl, type ExportScope } from "../lib/filteredexport";
import { EXPORT_LIMITS, capWarning, exportLimitLabel, normalizeExportLimit } from "../lib/exportlimit";
import { canExport, exportDisabledReason } from "../lib/exportdisable";
import { exportByteNote } from "../lib/exportbytes";

interface Props {
 columns: string[];
 scope: ExportScope;
 matched: number | null;
 /** Rows in the sheet when the count is exact; null when it is only a lower bound. */
 total: number | null;
 /** Applied journalled edits, so the note can say which bytes these are. */
 edits: number;
 onClose: () => void;
 /** Opens the existing 分卷导出 dialog with the columns picked here; offered only when the cap really cuts. */
 onOpenParts: (picked: string[]) => void;
}

// Pick the columns that leave the app. Links keep the current filter and order.
export function ExportColumnsDialog({ columns, scope, matched, total, edits, onClose, onOpenParts }: Props) {
  const [chosen, setChosen] = useState<string[]>(pickAll(columns).columns);
  const [limit, setLimit] = useState(100_000);
  const param = columnsParam(columns, chosen);
  const picked = normalizePick(columns, chosen);
  const rowsKnown = matched ?? total;
  // Opt-in: this runs a real split + merge + byte compare, so it is off by default.
  const [verify, setVerify] = useState(false);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<{ first: string; second: string } | null>(null);
  const [error, setError] = useState("");
  // The sentence says "incomplete"; this is the way out of that state.
  const capped = limit > 0 && (rowsKnown === null || rowsKnown > limit);

  const waitForVerify = async (jobId: string): Promise<string | null> => {
    for (let attempt = 0; attempt < 600; attempt += 1) {
      const state = await job(jobId);
      if (state.state === "done") return verifyResultLine(state.messages);
      if (state.state === "error" || state.error) throw new Error(state.error || "校验任务失败");
      setDone((current) =>
        current ? { first: current.first, second: `正在拆→合→比对… ${Math.round((state.fraction ?? 0) * 100)}%` } : current,
      );
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
    throw new Error("校验超时；后台仍在运行");
  };

  const exportWithVerify = async (url: string, label: string) => {
    setBusy(true);
    setError("");
    setDone({ first: "正在导出…", second: "导出完成后开始拆→合→逐字节比对。" });
    try {
      const response = await fetch(url);
      if (!response.ok) {
        setDone(null);
        setError(
          exportRefusalText(response.status, await response.text()) ??
            "导出失败：服务端没有给出可读原因；再导一次，若还失败把这句话发给我们",
        );
        return;
      }
      const blob = await response.blob();
      const href = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      const name = filenameFromDisposition(response.headers.get("content-disposition")) ?? "export.csv";
      anchor.href = href;
      anchor.download = name;
      document.body.appendChild(anchor);
      anchor.click();
      document.body.removeChild(anchor);
      setTimeout(() => URL.revokeObjectURL(href), 1000);
      const first = exportDoneLabel(label, rowsKnown, true, limit, name);
      setDone({ first, second: "正在拆→合→逐字节比对…" });
      const started = await verifyFile(scope.path, 5);
      const second = await waitForVerify(started.job);
      // No message means the job ended without a comparison result: say so instead of
      // inventing a pass, because a silent checkbox is the thing this project refuses.
      setDone({ first, second: second ?? "校验结束，但没有拿到比对结果（看一下服务日志）" });
    } catch (problem) {
      setError(`校验失败：${formatError(problem)}`);
      setDone(null);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="export-columns-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="export-columns-dialog-title">导出列</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <p className="hint">
          {exportCaption(scope, limit)} · {pickLabel(columns, chosen)}
        </p>
        <label className="hint">
          行数上限
          <select value={limit} onChange={(event) => setLimit(normalizeExportLimit(event.target.value))}>
            {EXPORT_LIMITS.map((option) => (
              <option key={option} value={option}>
                {exportLimitLabel(option)}
              </option>
            ))}
          </select>
        </label>
        <label className="hint">
          <input
            type="checkbox"
            checked={verify}
            onChange={(event) => {
              setVerify(event.target.checked);
              setDone(null);
              setError("");
            }}
            aria-label="导出后校验"
          />
          导出后校验（拆→合→逐字节比对；默认关闭，因为这是昂贵动作）
        </label>
        <div className="check-list">
          {columns.map((column) => (
            <label key={column} className="check-row">
              <input
                type="checkbox"
                checked={chosen.includes(column)}
                onChange={(event) => {
                  const next = event.target.checked
                    ? [...chosen, column]
                    : chosen.filter((entry) => entry !== column);
                  setChosen(normalizePick(columns, next));
                }}
              />
              {column}
            </label>
          ))}
        </div>
        {capWarning(matched, limit) ? <p className="hint warning">{capWarning(matched, limit)}</p> : null}
        {/* Picking columns already rebuilds the rows; say it here instead of after the download. */}
        <p className="hint">
          {exportByteNote({ edits, columns: param, limit, total: rowsKnown })}
          {capped ? (
            <>
              {" "}
              <button className="link-button" onClick={() => onOpenParts(picked)}>
                分卷导出全部…
              </button>
            </>
          ) : null}
        </p>
        <div className="report-controls">
          <button onClick={() => setChosen(pickAll(columns).columns)}>全选</button>
          <button onClick={() => setChosen([])}>全不选</button>
          {canExport(picked) ? (
            <>
              <a
                className="button-link"
                href={filteredExportUrl(scope, undefined, param, limit)}
                onClick={(event) => {
                  if (!verify) return;
                  event.preventDefault();
                  if (!busy) void exportWithVerify(event.currentTarget.href, "CSV · 所选列");
                }}
              >
                导出所选（CSV）
              </a>
              <a className="button-link" href={filteredExportUrl(scope, "xlsx", param, limit)}>
                xlsx
              </a>
              <a className="button-link" href={filteredExportUrl(scope, "json", param, limit)}>
                JSON
              </a>
              <a className="button-link" href={filteredExportUrl(scope, "ndjson", param, limit)}>
                NDJSON
              </a>
            </>
          ) : (
            <span className="hint export-disabled" aria-disabled="true">
              {exportDisabledReason(columns, picked)}
            </span>
          )}
        </div>
        {done ? (
          <div className="export-verify-result">
            <p>{done.first}</p>
            <p>{done.second}</p>
          </div>
        ) : null}
        {error ? <div className="error">{error}</div> : null}
      </section>
    </div>
  );
}
