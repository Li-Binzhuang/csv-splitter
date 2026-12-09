import { DialogKeys } from "./DialogKeys";
import { useState } from "react";

interface Props {
  columns: string[];
  current: string;
  onApply: (column: string) => void;
  onClose: () => void;
}

// Pick the column whose http(s)/data image URLs should render as thumbnails.
export function ImageColumnDialog({ columns, current, onApply, onClose }: Props) {
  const [column, setColumn] = useState(current);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog image-dialog" role="dialog" aria-modal="true" aria-labelledby="image-column-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="image-column-dialog-title">图片列</h2>
        <p className="hint">只渲染 http(s)/data 图片 URL；其他值保持文本。图片由浏览器直接加载。</p>
        <label>
          图片 URL 列
          <select value={column} onChange={(event) => setColumn(event.target.value)}>
            <option value="">不启用</option>
            {columns.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" onClick={() => onApply(column)}>
            应用
          </button>
        </div>
      </section>
    </div>
  );
}
