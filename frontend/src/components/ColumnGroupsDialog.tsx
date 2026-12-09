import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { groupSummary, type ColumnGroup } from "../lib/colgroups";

interface Props {
  columns: string[];
  groups: ColumnGroup[];
  onCreate: (name: string, columns: string[]) => void;
  onToggle: (group: ColumnGroup) => void;
  onDelete: (name: string) => void;
  onClose: () => void;
}

// Group columns by name; collapse hides only those columns and expand restores
// them, so the rest of the grid's hidden state is untouched.
export function ColumnGroupsDialog({ columns, groups, onCreate, onToggle, onDelete, onClose }: Props) {
  const [name, setName] = useState("");
  const [selected, setSelected] = useState<string[]>([]);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog groups-dialog" role="dialog" aria-modal="true" aria-labelledby="column-groups-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="column-groups-dialog-title">列分组</h2>
        <label>
          组名
          <input value={name} placeholder="例如：地址组" onChange={(event) => setName(event.target.value)} />
        </label>
        <label>
          选择列
          <select
            multiple
            value={selected}
            onChange={(event) => setSelected(Array.from(event.target.selectedOptions).map((option) => option.value))}
          >
            {columns.map((column) => (
              <option key={column} value={column}>
                {column}
              </option>
            ))}
          </select>
        </label>
        <div className="clean-actions">
          <button
            className="primary"
            disabled={!name.trim() || selected.length === 0}
            onClick={() => {
              onCreate(name.trim(), selected);
              setName("");
              setSelected([]);
            }}
          >
            创建分组
          </button>
        </div>
        {groups.length === 0 ? (
          <p className="hint">还没有分组。</p>
        ) : (
          <div className="groups-list">
            {groups.map((group) => (
              <div className="group-item" key={group.name}>
                <strong>{group.name}</strong>
                <span className="hint">{groupSummary(group)}</span>
                <button className="button-link" onClick={() => onToggle(group)}>
                  {group.collapsed ? "展开" : "折叠"}
                </button>
                <button className="button-link" onClick={() => onDelete(group.name)}>
                  删除
                </button>
              </div>
            ))}
          </div>
        )}
        <div className="clean-actions">
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
