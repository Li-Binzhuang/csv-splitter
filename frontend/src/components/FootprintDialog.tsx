// 「csvx 在这个目录里留下了什么」——**只列清单，不删任何东西**。
//
// 用户用到第三天，目录里会多出一堆他不敢删、也不知道能不能删的文件。这里把三类分开摆：
// 你自己的文件（绝不进可删那一栏）、csvx 生成（可以删）、看不出是谁写的（先别删）。

import { Fragment, useEffect, useRef, useState } from "react";
import { footprint as readFootprint } from "../lib/api";
import { footprint, footprintHeadline, footprintHiddenNote, footprintListChanged, footprintReadAt, footprintSections, footprintWindow, footprintWhen, formatBytes } from "../lib/footprint";
import { formatError } from "../lib/errors";
import { DialogKeys } from "./DialogKeys";

export function FootprintDialog({
  dir,
  onClose,
  onOpenSheet,
}: {
  dir: string;
  onClose: () => void;
  // 点到清单里的 `.csv` 就进那张表，和「目录体检」里点一行是同一件事。
  onOpenSheet: (path: string) => void;
}) {
  const [state, setState] = useState<{ items: ReturnType<typeof footprint>["items"]; summary: ReturnType<typeof footprint> } | null>(null);
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  // 「再看一遍」：面板开着时目录可能又多了东西，重开对话框太笨；失败时也靠它重试。
  const [attempt, setAttempt] = useState(0);
  // 点了要有反应：慢目录上这条请求可能要一会儿，按钮不能看起来像没按动。
  const [busy, setBusy] = useState(false);
  // 「这份清单是什么时候读回来的」：和每行的「改于」分开说，用户才知道刚才那一下读到的算不算新。
  const [readAt, setReadAt] = useState(0);
  // 重读后要不要把清单滚回顶部：位置是「第几行」的记忆，目录重排后它就不再指向同一行。
  // 但目录没变（同名同序）时不该打断阅读——所以记着上一次的文件名先后，只比它。
  const box = useRef<HTMLElement | null>(null);
  const lastPaths = useRef<string[]>([]);

  useEffect(() => {
    setError("");
    setNote("");
    setBusy(true);
    void (async () => {
      try {
        const listing = await readFootprint(dir);
        const summary = footprint(listing.files);
        const readBack = Date.now();
        setWhen(readBack);
        setReadAt(readBack);
        const paths = summary.items.map((item) => item.path);
        const reordered = footprintListChanged(lastPaths.current, paths);
        lastPaths.current = paths;
        setState({ items: summary.items, summary });
        // 重排了就回到顶部，并把「这份清单读于…」一并刷新（上面 setWhen/setReadAt 已经做了）。
        if (reordered && box.current) box.current.scrollTop = 0;
        if (listing.truncated) setNote(`文件太多，只列了前 ${listing.count} 个（这个目录不止这些）`);
      } catch (problem) {
        setError(formatError(problem));
      } finally {
        setBusy(false);
      }
    })();
  }, [dir, attempt]);

  // 行里「几分钟前」用同一个「现在」算：一列里出现两种现在会前后矛盾。
  // 但「再看一遍」要把这个「现在」一起往前挪——否则面板开十分钟后重读，时间还是按刚打开那一刻算的。
  const [when, setWhen] = useState(() => Date.now());
  // 但"现在"自己也得走：面板开着不动时，每行「改于」和上面那句「读于」都不会自己往前走，
  // 用户开着十分钟也看不出这屏已经放了十分钟。每 30 秒往前挪一格——纯本地计时，不发请求。
  useEffect(() => {
    const tick = window.setInterval(() => setWhen(Date.now()), 30_000);
    return () => window.clearInterval(tick);
  }, []);
  const summary = state?.summary ?? footprint([]);
  // 大目录一次全画会拖慢（后端最多 5000 条），先画前 200 条并说清还剩多少。
  const windowed = footprintWindow(summary.items);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section
        ref={box}
        className="dialog footprint-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="footprint-title"
        onClick={(event) => event.stopPropagation()}
      >
        <DialogKeys onClose={onClose} />
        <h2 id="footprint-title">这个目录里有什么</h2>
        <p className="hint">{footprintHeadline(summary, error)}</p>
        {/* 清单读回来的时刻单独说一句：每一行的「改于」说的是文件，不是这一屏。 */}
        {footprintReadAt(readAt, when) ? <p className="hint footprint-readat">{footprintReadAt(readAt, when)}</p> : null}
        {summary.items.length > 0 ? (
          <table className="book-table footprint-table">
            <thead>
              <tr>
                <th>文件</th>
                <th>大小</th>
                <th>改于</th>
                <th>这是谁的</th>
              </tr>
            </thead>
            <tbody>
              {/* 三类分开摆：段标题挡住「我自己的文件」和「csvx 留下的」被看混。 */}
              {footprintSections(windowed.shown).map((section) => (
                <Fragment key={section.bucket}>
                  <tr className="footprint-section" data-bucket={section.bucket}>
                    <td colSpan={4}>
                      {section.label}（{section.items.length}）
                    </td>
                  </tr>
                  {section.items.map((item) => (
                    <tr key={item.path} data-bucket={item.bucket}>
                      <td>
                        {/* 只有能当表打开的名字才做成按钮；`.idx` / `.journal` 点开没有意义。 */}
                        {/\.csv$/i.test(item.path) ? (
                          <button className="link-button" onClick={() => onOpenSheet(item.path)}>
                            {item.path}
                          </button>
                        ) : (
                          item.path
                        )}
                      </td>
                      <td>{formatBytes(item.bytes)}</td>
                      {/* 后端给了时间就按远近说（和「目录体检」同一套说法），没给就空着不编。 */}
                      <td className="hint">{footprintWhen(item.modified, when)}</td>
                      <td className="hint">{item.note}</td>
                    </tr>
                  ))}
                </Fragment>
              ))}
            </tbody>
          </table>
        ) : null}
        {footprintHiddenNote(windowed.hidden) ? (
          <p className="hint">{footprintHiddenNote(windowed.hidden)}</p>
        ) : null}
        {note ? <p className="hint">{note}</p> : null}
        {/* 删除是用户的决定，不是这个面板的：这里只说明，不做动作。 */}
        <p className="hint footprint-note">
          这里不会删任何东西：标着「可以删」的只是说删了不影响原数据。
        </p>
        {error ? <div className="error">{error}</div> : null}
        <div className="dialog-actions">
          <button onClick={() => setAttempt((n) => n + 1)} disabled={busy}>
            {busy ? "正在读…" : "再看一遍"}
          </button>
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
