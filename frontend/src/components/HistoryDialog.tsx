// 「编辑历史」：把 journal 里那串内部记录摆到用户面前。
//
// 这是**唯一能正面赢 Excel 的地方**：Excel 只有 undo 栈（退一步、再退一步，退过头回不来，
// 也说不清「这半小时改了哪几格」）。我们本来就有可回溯的 journal，只是它停在后台。

import { useEffect, useState } from "react";
import { journal, undoEdit, type JournalResponse } from "../lib/api";
import { historyNote, historyRows, rewindImpact, rewindSentence } from "../lib/editlog";
import { formatError } from "../lib/errors";
import { DialogKeys } from "./DialogKeys";

export function HistoryDialog({
  path,
  onClose,
  onChanged,
}: {
  path: string;
  onClose: () => void;
  onChanged: () => void;
}) {
  const [state, setState] = useState<JournalResponse | null>(null);
  const [busy, setBusy] = useState(false);
  // 影响范围先摆出来再让人点确认：不用系统 confirm（它会挡住界面，也说不出上下文）。
  const [pending, setPending] = useState<{ keepBefore: number; steps: number; cells: number } | null>(null);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");

  const load = async () => {
    try {
      setState(await journal(path));
    } catch (problem) {
      setError(formatError(problem));
    }
  };

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path]);

  const rows = historyRows(state?.operations ?? []).slice(0, 200);

  // 撤回到某一条之前：先算影响，再让用户确认，最后按步数逐次 undo（每步都可重做）。
  const askRewind = (keepBefore: number) => {
    const impact = rewindImpact(rows, keepBefore);
    if (impact.steps === 0) {
      setNotice(rewindSentence(0, 0));
      return;
    }
    setPending({ keepBefore, steps: impact.steps, cells: impact.cells });
  };

  const rewind = async (keepBefore: number) => {
    const impact = rewindImpact(rows, keepBefore);
    setPending(null);
    setBusy(true);
    setError("");
    try {
      let undone = 0;
      for (let step = 0; step < impact.steps; step += 1) {
        await undoEdit(path);
        undone += 1;
      }
      setNotice(`已退回 ${undone} 步（影响 ${impact.cells} 格）；点「重做」可以再回来`);
      await load();
      onChanged();
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section
        className="dialog history-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="history-title"
        onClick={(event) => event.stopPropagation()}
      >
        <DialogKeys onClose={onClose} />
        <h2 id="history-title">编辑历史</h2>
        <p className="hint">{path} · {historyNote(state?.count ?? 0)}</p>
        {state && state.count > 0 ? (
          <table className="book-table history-table">
            <thead>
              <tr>
                <th>#</th>
                <th>改了什么</th>
                <th>规模</th>
                <th>撤回到这里之前</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.number}>
                  <td>{row.number}</td>
                  <td>{row.text}</td>
                  <td>{row.cells} 格</td>
                  <td>
                    <button className="link-button" disabled={busy} onClick={() => askRewind(row.number)}>
                      退回到这之前
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : null}
        {state && state.count === 0 ? <p className="hint">还没有记录：改一格之后回来看看。</p> : null}
        <p className="hint history-gap">
          这一版**不显示时间、也不显示改前的值**：journal 目前不记这两样（记在 `docs/NIGHT_QUEUE.md`，白天决定要不要改格式）。
          能看到的是「改了哪一格、改成了什么」。
        </p>
        {pending ? (
          <div className="history-confirm" role="alert">
            <p className="hint">{rewindSentence(pending.steps, pending.cells)}。</p>
            <button className="danger" disabled={busy} onClick={() => void rewind(pending.keepBefore)}>
              确认退回 {pending.steps} 步
            </button>
            <button disabled={busy} onClick={() => { setPending(null); setNotice("没有动：取消撤回了"); }}>
              取消
            </button>
          </div>
        ) : null}
        {notice ? <p className="hint" role="status">{notice}</p> : null}
        {error ? <div className="error">{error}</div> : null}
        <div className="dialog-actions">
          <button onClick={() => void load()} disabled={busy}>
            刷新
          </button>
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
