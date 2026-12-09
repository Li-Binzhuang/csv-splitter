import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { rows } from "../lib/api";
import { formatError } from "../lib/errors";
import {
  SNAPSHOT_SAMPLE,
  clearPair,
  diffHeadline,
  diffRows,
  diffSnapshots,
  fingerprint,
  loadSnapshots,
  pairFor,
  putSide,
  rowPreview,
  sameSnapshot,
  saveSnapshots,
  snapshotLabel,
  swapPair,
  type SnapshotSide,
} from "../lib/snapshotdiff";

interface Props {
  path: string;
  where: string;
  order: string;
  mode: "all" | "any";
  onClose: () => void;
}

// Two saved filter results side by side: save A, change the filter, save B, and
// the dialog lists exactly the rows one side has and the other does not.
export function SnapshotCompareDialog({ path, where, order, mode, onClose }: Props) {
  const [store, setStore] = useState(() => loadSnapshots());
  const [busy, setBusy] = useState<"" | "a" | "b">("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [showRows, setShowRows] = useState(true);
  const pair = pairFor(store, path);
  const diff = pair.a && pair.b && !sameSnapshot(pair.a, pair.b) ? diffSnapshots(pair.a, pair.b) : null;
  const identical = sameSnapshot(pair.a, pair.b);

  const persist = (next: typeof store) => {
    setStore(next);
    saveSnapshots(next);
  };

  const saveSide = async (side: "a" | "b") => {
    setBusy(side);
    setError("");
    setNotice("");
    try {
      const page = await rows({
        path,
        start: 0,
        count: SNAPSHOT_SAMPLE,
        where: mode === "all" ? where || undefined : undefined,
        whereAny: mode === "any" ? where || undefined : undefined,
        order: order || undefined,
      });
      const snapshot: SnapshotSide = {
        where,
        order,
        rows: page.rows.map((row) => fingerprint(row)),
        total: page.total,
        at: new Date().toISOString(),
      };
      persist(putSide(store, path, side, snapshot));
      setNotice(`已保存 ${side.toUpperCase()}：${snapshot.rows.length} 行样本（后端共 ${snapshot.total.toLocaleString()} 行）`);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy("");
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog snapshot-dialog" role="dialog" aria-modal="true" aria-labelledby="snapshot-compare-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="snapshot-compare-dialog-title">快照对比</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <p className="hint">
          当前视图：{where.trim() === "" ? "全部行" : "已筛选"} ·{" "}
          {order.trim() === "" ? "原始顺序" : "已排序"}；每次保存取前 {SNAPSHOT_SAMPLE.toLocaleString()} 行样本。
        </p>

        <table className="snapshot-table">
          <thead>
            <tr>
              <th>快照</th>
              <th>内容</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            {(["a", "b"] as const).map((side) => (
              <tr key={side}>
                <td>{side.toUpperCase()}</td>
                <td>{snapshotLabel(pair[side])}</td>
                <td>
                  <button onClick={() => void saveSide(side)} disabled={busy !== ""}>
                    {busy === side ? "读取中…" : "保存当前结果"}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>

        <div className="snapshot-actions">
          <button
            onClick={() => persist(swapPair(store, path))}
            disabled={busy !== "" || (!pair.a && !pair.b)}
          >
            交换 A / B
          </button>
          <button
            onClick={() => {
              persist(clearPair(store, path));
              setNotice("已清除两张快照");
            }}
            disabled={busy !== "" || (!pair.a && !pair.b)}
          >
            清除
          </button>
        </div>

        {error ? <div className="error">{error}</div> : null}
        {notice && !error ? <div className="notice">{notice}</div> : null}

        {identical ? (
          <p className="hint">A 与 B 内容相同，差异为 0。</p>
        ) : diff && pair.a && pair.b ? (
          <>
            <div className="snapshot-summary" aria-label="差异汇总">
              {diffHeadline(pair.a, pair.b, diff)}
            </div>
            <p className="hint">
              差异 = 仅 A + 仅 B = {diff.onlyA.length} + {diff.onlyB.length} = {diff.symmetric}（对称差）
              ；两侧合计涉及 {diff.union} 种行。
            </p>
            {pair.a.total > pair.a.rows.length || pair.b.total > pair.b.rows.length ? (
              <p className="notice">
                至少一侧超过 {SNAPSHOT_SAMPLE.toLocaleString()} 行，以上差异只对样本成立；
                把筛选缩小到 {SNAPSHOT_SAMPLE.toLocaleString()} 行以内即可得到全量差异。
              </p>
            ) : (
              <p className="hint">两侧都不超过 {SNAPSHOT_SAMPLE.toLocaleString()} 行，以上差异是全量结果。</p>
            )}
            <div className="report-controls">
              <button className="link-button" onClick={() => setShowRows((value) => !value)}>
                {showRows ? "隐藏差异行" : `显示差异行（${diff.symmetric}）`}
              </button>
            </div>
            {showRows ? (
              <table className="snapshot-table snapshot-rows">
                <thead>
                  <tr>
                    <th>只在</th>
                    <th>行内容</th>
                  </tr>
                </thead>
                <tbody>
                  {diffRows(diff, 30).map((entry, index) => (
                    <tr key={`${entry.side}-${index}`}>
                      <td>{entry.side === "a" ? "A" : "B"}</td>
                      <td>{rowPreview(entry.row)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : null}
          </>
        ) : (
          <p className="hint">先保存 A 与 B 两张快照，再回来对比；差异会逐行列出。</p>
        )}
      </section>
    </div>
  );
}
