import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { cellAddress } from "../lib/grid";
import { replyCountLabel, replyTimeLabel, type CellReply } from "../lib/replies";

interface Props {
  row: number;
  col: number;
  value: string;
  replies: CellReply[];
  onSave: (text: string) => void;
  onReply: (text: string) => void;
  onDeleteReply: (index: number) => void;
  onClose: () => void;
}

// A note plus its replies: the note says what the cell means, each reply is one
// later remark on the same thread. Everything stays in this browser.
export function CommentDialog({
  row,
  col,
  value,
  replies,
  onSave,
  onReply,
  onDeleteReply,
  onClose,
}: Props) {
  const [text, setText] = useState(value);
  const [reply, setReply] = useState("");

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog comment-thread-dialog" role="dialog" aria-modal="true" aria-labelledby="comment-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="comment-dialog-title">备注 · {cellAddress(row, col)}</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>
        <textarea
          className="comment-box"
          value={text}
          placeholder="给这个单元格留个提醒（只存在本机浏览器）"
          onChange={(event) => setText(event.target.value)}
          rows={3}
        />

        <section className="reply-thread" aria-label="回复">
          <header className="reply-head">
            <strong>回复</strong>
            <span className="hint">{replyCountLabel(replies.length)}</span>
          </header>
          {replies.length === 0 ? (
            <p className="hint">还没有回复：把后续结论写在这里，和这条批注一起保存。</p>
          ) : (
            <ol className="reply-list">
              {replies.map((entry, index) => (
                <li key={`${entry.at}-${index}`} className="reply-item" data-reply-item={index}>
                  <span className="reply-text">{entry.text}</span>
                  <span className="reply-meta">
                    {replyTimeLabel(entry.at)}
                    <button
                      className="link-button"
                      aria-label={`删除第 ${index + 1} 条回复`}
                      onClick={() => onDeleteReply(index)}
                    >
                      删除
                    </button>
                  </span>
                </li>
              ))}
            </ol>
          )}
          <div className="reply-compose">
            <input
              value={reply}
              placeholder="写一条回复，回车添加"
              aria-label="回复内容"
              onChange={(event) => setReply(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== "Enter") return;
                event.preventDefault();
                if (reply.trim() === "") return;
                onReply(reply);
                setReply("");
              }}
            />
            <button
              onClick={() => {
                if (reply.trim() === "") return;
                onReply(reply);
                setReply("");
              }}
              disabled={reply.trim() === ""}
            >
              添加回复
            </button>
          </div>
        </section>

        <p className="hint">批注和回复都不会写进表格或日志；把文字清空就是删除这条批注。</p>
        <footer className="dialog-actions">
          <button
            onClick={() => {
              onSave(text);
              onClose();
            }}
          >
            保存备注
          </button>
        </footer>
      </section>
    </div>
  );
}
