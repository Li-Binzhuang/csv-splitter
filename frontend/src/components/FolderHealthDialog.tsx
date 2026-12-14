// 目录级体检：一个目录里十几张表，一次看完「先处理哪三张」。
//
// 复用单表体检的全部判定（ragged / 空值 / 像数字的文本 / 写法不一致 / 重复），所以两处口径永远一致：
// 这里只是把每张表的结果排个序，一行一条。

import { useState } from "react";
import { analyze, listFiles, rows } from "../lib/api";
import { healthFindings } from "../lib/health";
import { numberTextColumns } from "../lib/numbertext";
import { variantColumns } from "../lib/variants";
import { folderSummary, firstThree, rankSheets, verdictLabel, type SheetHealth } from "../lib/folderhealth";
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

  const scan = async () => {
    setBusy(true);
    setError("");
    setSheets(null);
    try {
      const listing = await listFiles(dir);
      const paths = listing.files.map((file) => file.path).filter((path) => /\.csv$/i.test(path));
      setStatus(`正在看 ${paths.length} 张表…`);
      const collected: SheetHealth[] = [];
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
        } catch {
          // 单张表读失败不该毁掉整次扫描：跳过它，其余照旧排。
          continue;
        }
        setStatus(`已看 ${collected.length} / ${paths.length} 张…`);
      }
      setSheets(collected);
      setStatus("");
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const ranked = rankSheets(sheets ?? []);
  const top = firstThree(ranked);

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
        {sheets === null || sheets.length === 0 ? (
          <button className="primary" disabled={busy} onClick={() => void scan()}>
            {busy ? status || "正在看…" : "开始看"}
          </button>
        ) : null}
        {sheets !== null && sheets.length > 0 ? (
          <>
            <p className="hint folder-health-summary">
              {folderSummary(ranked)}
              {top.length > 0 ? `；先看：${top.join("、")}` : ""}
            </p>
            <table className="book-table folder-health-table">
              <thead>
                <tr>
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
