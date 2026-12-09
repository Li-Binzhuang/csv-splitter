import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { commentEntries, filterComments } from "../lib/commentlist";
import { buildCommentCsv, commentCsvName } from "../lib/commentcsv";
import { buildCommentMarkdown, commentMdName } from "../lib/commentmd";
import { highlightParts } from "../lib/commenthighlight";

interface Props {
  path: string;
  columns: string[];
  store: Record<string, Record<string, string> | undefined>;
  onJump: (row: number, col: number) => void;
  onDelete: (address: string) => void;
  onClose: () => void;
}

// All cell notes for this sheet in one list: filter, jump to the cell, delete.
export function CommentsDialog({ path, columns, store, onJump, onDelete, onClose }: Props) {
  const [query, setQuery] = useState("");
  const entries = filterComments(commentEntries(store, path), query);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog comments-dialog" role="dialog" aria-modal="true" aria-labelledby="comments-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="comments-dialog-title">批注列表</h2>
        <label>
          搜索批注或地址
          <input
            value={query}
            placeholder="例如：金额 / B3"
            onChange={(event) => setQuery(event.target.value)}
          />
        </label>
        <p className="hint">共 {entries.length} 条批注（仅浏览器本地，不入后端）</p>
        <div className="comments-list">
          {entries.length === 0 ? (
            <p className="hint">没有批注。</p>
          ) : (
            entries.map((entry) => (
              <article className="comment-item" key={entry.address}>
                <button className="button-link" onClick={() => onJump(entry.row, entry.col)}>
                  {entry.address}
                </button>
                <span className="comment-text">
                  {highlightParts(entry.text, query).map((part, index) =>
                    part.hit ? (
                      <mark key={index}>{part.text}</mark>
                    ) : (
                      <span key={index}>{part.text}</span>
                    ),
                  )}
                </span>
                <button className="button-link" onClick={() => onDelete(entry.address)}>
                  删除
                </button>
              </article>
            ))
          )}
        </div>
        <div className="clean-actions">
          <button
            disabled={entries.length === 0}
            onClick={() => {
              const blob = new Blob([buildCommentCsv(entries, columns)], {
                type: "text/csv;charset=utf-8",
              });
              const href = URL.createObjectURL(blob);
              const anchor = document.createElement("a");
              anchor.href = href;
              anchor.download = commentCsvName(path);
              anchor.click();
              setTimeout(() => URL.revokeObjectURL(href), 1000);
            }}
          >
            导出 CSV（{entries.length} 条）
          </button>
          <button
            disabled={entries.length === 0}
            onClick={() => {
              const blob = new Blob([buildCommentMarkdown(entries, columns)], {
                type: "text/markdown;charset=utf-8",
              });
              const href = URL.createObjectURL(blob);
              const anchor = document.createElement("a");
              anchor.href = href;
              anchor.download = commentMdName(path);
              anchor.click();
              setTimeout(() => URL.revokeObjectURL(href), 1000);
            }}
          >
            导出 Markdown（{entries.length} 条）
          </button>
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
