import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import {
  NAME_MAX,
  addName,
  namesSummary,
  rangeLabel,
  rangeSize,
  removeName,
  type NameStore,
  type NamedRange,
} from "../lib/names";

interface Props {
  path: string;
  /** Current selection rectangle, or null when no cell is selected. */
  selection: NamedRange | null;
  store: NameStore;
  onChange: (store: NameStore) => void;
  onJump: (range: NamedRange) => void;
  onClose: () => void;
}

// Named ranges as a list: create one from the current selection, jump to one, or
// delete it. The only thing typed is the name itself — never a cell address.
export function NameManagerDialog({ path, selection, store, onChange, onJump, onClose }: Props) {
  const [draft, setDraft] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const names = store[path] ?? [];

  const create = () => {
    if (!selection) {
      setError("先在表格里选中一片单元格");
      return;
    }
    const result = addName(store, path, draft, selection);
    if (result.error) {
      setError(result.error);
      return;
    }
    onChange(result.store);
    setDraft("");
    setError("");
    setNotice(`已命名「${draft.trim()}」→ ${rangeLabel(selection)}`);
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog name-manager-dialog" role="dialog" aria-modal="true" aria-labelledby="name-manager-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="name-manager-dialog-title">单元格名称</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <p className="hint">
          {namesSummary(names)} · {path}
        </p>

        <div className="name-create">
          <label>
            名称
            <input
              value={draft}
              maxLength={NAME_MAX}
              placeholder="例如 销售额"
              aria-label="名称"
              onChange={(event) => {
                setDraft(event.target.value);
                setError("");
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  create();
                }
              }}
            />
          </label>
          <span className="name-range">
            当前选区：{selection ? `${rangeLabel(selection)}（${rangeSize(selection)} 格）` : "未选中"}
          </span>
          <button onClick={create} disabled={!selection || draft.trim() === ""}>
            用当前选区创建
          </button>
        </div>
        {error ? <div className="error">{error}</div> : null}
        {notice && !error ? <div className="notice">{notice}</div> : null}

        {names.length === 0 ? (
          <p className="hint">还没有名称：选中一片单元格，输入名称后点「用当前选区创建」。</p>
        ) : (
          <table className="name-manager-table">
            <thead>
              <tr>
                <th>名称</th>
                <th>区域</th>
                <th>单元格数</th>
                <th>操作</th>
              </tr>
            </thead>
            <tbody>
              {names.map((entry) => (
                <tr key={entry.name} data-name-row={entry.name}>
                  <td>{entry.name}</td>
                  <td>{rangeLabel(entry)}</td>
                  <td>{rangeSize(entry).toLocaleString()}</td>
                  <td>
                    <button className="link-button" onClick={() => onJump(entry)}>
                      跳转
                    </button>
                    <button
                      className="link-button"
                      onClick={() => {
                        onChange(removeName(store, path, entry.name));
                        setNotice(`已删除「${entry.name}」`);
                      }}
                    >
                      删除
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}

        <footer className="dialog-actions">
          <span className="hint">
            名称存在本地，不改文件；同名不重复，且不能用 A1 这类地址。
          </span>
          <button className="link-button" onClick={onClose}>
            完成
          </button>
        </footer>
      </section>
    </div>
  );
}
