import { DialogKeys } from "./DialogKeys";
import { useEffect, useState } from "react";
import { analyze, validate, type StatsResponse, type ValidateResponse } from "../lib/api";
import { qualityBrief, qualityChecks, qualityScore, validateCounts } from "../lib/quality";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  onClose: () => void;
}

// Facts come from /analyze; duplicate counts come from /validate. The score is
// arithmetic over those backend numbers, shown with per-column detail.
export function QualityDialog({ path, onClose }: Props) {
  const [profile, setProfile] = useState<StatsResponse | null>(null);
  const [report, setReport] = useState<ValidateResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    analyze(path)
      .then((response) => {
        if (alive) setProfile(response);
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  const emptyCells = profile ? profile.columns.reduce((sum, column) => sum + column.empty, 0) : 0;
  const mixedColumns = profile ? profile.columns.filter((column) => column.mixedTypes).length : 0;
  const rows = profile?.columns[0]?.rows ?? 0;
  const duplicates = report ? validateCounts(report.counts).unique : 0;
  const summary = qualityScore({ rows, emptyCells, mixedColumns, duplicateValues: duplicates });

  const run = async () => {
    if (!profile) return;
    setBusy(true);
    setError("");
    try {
      const response = await validate(path, qualityChecks(profile.columns.map((column) => column.name)));
      setReport(response);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog quality-dialog" role="dialog" aria-modal="true" aria-labelledby="quality-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="quality-dialog-title">数据质量</h2>
        {profile ? (
          <>
            <p className="hint">{qualityBrief({ rows, emptyCells, mixedColumns, duplicateValues: duplicates })}</p>
            <div className="quality-score">
              <strong>{summary.score}</strong>
              <span>{summary.grade}</span>
              <span className="hint">
                {report ? `唯一性校验覆盖 ${report.checked}/${report.rows} 行` : "尚未运行唯一性校验"}
              </span>
            </div>
            <div className="quality-table">
              <table>
                <thead>
                  <tr>
                    <th>列</th>
                    <th>空值</th>
                    <th>非空</th>
                    <th>去重</th>
                    <th>混类型</th>
                  </tr>
                </thead>
                <tbody>
                  {profile.columns.map((column) => (
                    <tr key={column.name}>
                      <td>{column.name}</td>
                      <td>{column.empty}</td>
                      <td>{column.nonEmpty}</td>
                      <td>{column.distinct}</td>
                      <td>{column.mixedTypes ? "是" : "否"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {report ? (
              <p className="hint">
                重复值违例（按列累计）{duplicates.toLocaleString()} · 空值违例 {validateCounts(report.counts).empty.toLocaleString()} ·
                {report.partial ? "部分校验" : "完整校验"}
              </p>
            ) : null}
          </>
        ) : null}
        {error ? <div className="error">{error}</div> : null}
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
          <button className="primary" disabled={busy || !profile} onClick={() => void run()}>
            {busy ? "校验中…" : "运行重复/空值校验"}
          </button>
        </div>
      </section>
    </div>
  );
}
