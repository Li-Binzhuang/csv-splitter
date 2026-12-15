// 「csvx 在这个目录里留下了什么」——**只列清单，不删任何东西**。
//
// 用户用到第三天，目录里会多出一堆他不敢删、也不知道能不能删的文件。这里把三类分开摆：
// 你自己的文件（绝不进可删那一栏）、csvx 生成（可以删）、看不出是谁写的（先别删）。

import { useEffect, useState } from "react";
import { footprint as readFootprint } from "../lib/api";
import { footprint, footprintSentence, formatBytes } from "../lib/footprint";
import { formatError } from "../lib/errors";
import { DialogKeys } from "./DialogKeys";

export function FootprintDialog({ dir, onClose }: { dir: string; onClose: () => void }) {
  const [state, setState] = useState<{ items: ReturnType<typeof footprint>["items"]; summary: ReturnType<typeof footprint> } | null>(null);
  const [error, setError] = useState("");
  const [note, setNote] = useState("");

  useEffect(() => {
    void (async () => {
      try {
        const listing = await readFootprint(dir);
        const summary = footprint(listing.files);
        setState({ items: summary.items, summary });
        if (listing.truncated) setNote(`文件太多，只列了前 ${listing.count} 个（这个目录不止这些）`);
      } catch (problem) {
        setError(formatError(problem));
      }
    })();
  }, [dir]);

  const summary = state?.summary ?? footprint([]);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section
        className="dialog footprint-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="footprint-title"
        onClick={(event) => event.stopPropagation()}
      >
        <DialogKeys onClose={onClose} />
        <h2 id="footprint-title">这个目录里有什么</h2>
        <p className="hint">{footprintSentence(summary)}</p>
        {summary.items.length > 0 ? (
          <table className="book-table footprint-table">
            <thead>
              <tr>
                <th>文件</th>
                <th>大小</th>
                <th>这是谁的</th>
              </tr>
            </thead>
            <tbody>
              {summary.items.map((item) => (
                <tr key={item.path} data-bucket={item.bucket}>
                  <td>{item.path}</td>
                  <td>{formatBytes(item.bytes)}</td>
                  <td className="hint">{item.note}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : null}
        {note ? <p className="hint">{note}</p> : null}
        {/* 删除是用户的决定，不是这个面板的：这里只说明，不做动作。 */}
        <p className="hint footprint-note">
          这里不会删任何东西：标着「可以删」的只是说删了不影响原数据。
        </p>
        {error ? <div className="error">{error}</div> : null}
        <div className="dialog-actions">
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
