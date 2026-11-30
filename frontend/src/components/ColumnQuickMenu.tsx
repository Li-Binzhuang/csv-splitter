import { useEffect, useState } from "react";
import { stats } from "../lib/api";
import {
  emptyClause,
  notEmptyClause,
  quickValues,
  valueClause,
  type QuickValue,
} from "../lib/columnmenu";
import { formatError } from "../lib/errors";
import { STYLE_COLORS, type ColumnStyle, type ColumnAlign } from "../lib/columnstyle";
import {
  countLines,
  emptyRateCopyLabel,
  emptyRateCopyText,
  uniqueCopyLabel,
  uniqueCopyText,
  uniquenessHint,
} from "../lib/columnstat";
import type { SampledColumn } from "../lib/api";

interface Props {
  path: string;
  column: string;
  x: number;
  y: number;
  onAdd: (clause: string) => void;
  onMore: () => void;
  style: ColumnStyle;
  onStyle: (patch: Partial<ColumnStyle>) => void;
  onBatchStyle?: (target: "numeric" | "text") => void;
  widthLocked?: boolean;
  filterText?: string;
  onSort?: (direction: "asc" | "desc") => void;
  onClearFilter?: () => void;
  barsHidden?: boolean;
  onToggleBars?: () => void;
  onPeek?: () => void;
  onCopyValues?: () => void;
  onCopyTop?: () => void;
  typeOverrideLabel?: string;
  typeForced?: boolean;
  onForceType?: (forced: "text" | "number" | null) => void;
  onDuplicates?: () => void;
  typeText?: string;
  typeLabel?: string;
  onCopyType?: () => void;
  onWidthLock?: () => void;
  onWidthReset?: () => void;
  sample: SampledColumn | null;
  onFocus: () => void;
  onAlias: () => void;
  onClose: () => void;
}

// The header shortcut menu: filter empty, keep only non-empty, or pick one of the
// sampled values. Every item produces the same clause the filter dialog would,
// so nothing here is a second grammar.
export function ColumnQuickMenu({ path, column, x, y, onAdd, onMore, style, onStyle, onBatchStyle, filterText, onSort, onClearFilter, barsHidden, onToggleBars, onPeek, onCopyValues, onCopyTop, onDuplicates, typeOverrideLabel, typeForced, onForceType, typeText, typeLabel, onCopyType, widthLocked, onWidthLock, onWidthReset, sample, onFocus, onAlias, onClose }: Props) {
  const [values, setValues] = useState<QuickValue[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    let alive = true;
    stats(path, 5_000)
      .then((sampled) => {
        if (!alive) return;
        const found = sampled.columns.find((entry) => entry.name === column);
        setValues(quickValues(found?.top ?? []));
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path, column]);

  useEffect(() => {
    const close = () => onClose();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  const add = (clause: string | null) => {
    if (!clause) return;
    onAdd(clause);
    onClose();
  };

  return (
    <ul
      className="context-menu column-menu"
      style={{ left: x, top: y }}
      onMouseDown={(event) => event.stopPropagation()}
    >
      <li className="menu-note">{column}</li>
      {sample ? <li className="menu-note">{uniquenessHint(sample)}</li> : null}
      {sample
        ? countLines(sample).map((line) => (
            <li key={line} className="menu-note">
              {line}
            </li>
          ))
        : null}
      <li>
        <button onClick={() => add(emptyClause(column))}>只显示空值</button>
      </li>
      <li>
        <button onClick={() => add(notEmptyClause(column))}>排除空值</button>
      </li>
      <li>
        <button
          onClick={() => {
            onMore();
            onClose();
          }}
        >
          更多筛选…
        </button>
      </li>
      {values.length > 0 ? <li className="menu-note">常见值（采样）</li> : null}
      {values.map((entry) => (
        <li key={entry.value}>
          <button onClick={() => add(valueClause(column, entry.value))}>
            {entry.value} <span className="hint">×{entry.count}</span>
          </button>
        </li>
      ))}
      <li>
        <button
          onClick={() => {
            onFocus();
            onClose();
          }}
        >
          只看这一列
        </button>
      </li>
      <li>
        <button
          onClick={() => {
            onAlias();
            onClose();
          }}
        >
          设置列别名…
        </button>
      </li>
      {onSort ? (
        <li className="style-row">
          <button
            className="style-choice"
            onClick={() => {
              onSort("asc");
              onClose();
            }}
          >
            按本列升序
          </button>
          <button
            className="style-choice"
            onClick={() => {
              onSort("desc");
              onClose();
            }}
          >
            按本列降序
          </button>
        </li>
      ) : null}
      <li className="style-row">
        <button
          className="style-choice"
          onClick={() => {
            void navigator.clipboard?.writeText(column);
          }}
        >
          复制列名
        </button>
        <button
          className="style-choice"
          disabled={(filterText ?? "").trim() === ""}
          onClick={() => {
            if ((filterText ?? "").trim() !== "") void navigator.clipboard?.writeText(filterText ?? "");
          }}
        >
          复制本列筛选条件
        </button>
        {onClearFilter ? (
          <button
            className="style-choice"
            disabled={(filterText ?? "").trim() === ""}
            onClick={() => {
              onClearFilter();
              onClose();
            }}
          >
            清空本列筛选
          </button>
        ) : null}
      </li>
      <li className="menu-note">样式（仅显示，不改数据）</li>
      <li className="style-row">
        {(["left", "center", "right"] as ColumnAlign[]).map((align) => (
          <button
            key={align}
            className={style.align === align ? "style-choice active" : "style-choice"}
            onClick={() => onStyle({ align })}
          >
            {{ left: "左", center: "中", right: "右" }[align]}
          </button>
        ))}
        <button
          className={style.bold ? "style-choice active" : "style-choice"}
          onClick={() => onStyle({ bold: !style.bold })}
        >
          粗
        </button>
      </li>
      <li className="style-row">
        {STYLE_COLORS.map((color) => (
          <button
            key={color || "none"}
            className={style.color === color ? "swatch-choice active" : "swatch-choice"}
            style={color ? { background: color } : undefined}
            title={color || "默认颜色"}
            onClick={() => onStyle({ color })}
          >
            {color ? "" : "无"}
          </button>
        ))}
      </li>
      {onCopyType ? (
        <li className="style-row">
          <button
            className="style-choice"
            title={typeText}
            onClick={() => {
              onCopyType();
              onClose();
            }}
          >
            {typeLabel ?? "复制数据类型"}
          </button>
        </li>
      ) : null}
      {sample ? (
        <li className="style-row">
          <button
            className="style-choice"
            onClick={() => {
              void navigator.clipboard?.writeText(emptyRateCopyText(sample));
            }}
          >
            {emptyRateCopyLabel(sample)}
          </button>
        </li>
      ) : null}
      {sample ? (
        <li className="style-row">
          <button
            className="style-choice"
            onClick={() => {
              void navigator.clipboard?.writeText(uniqueCopyText(sample));
            }}
          >
            {uniqueCopyLabel(sample)}
          </button>
        </li>
      ) : null}
      {onDuplicates ? (
        <li className="style-row">
          <button
            className="style-choice"
            onClick={() => {
              onDuplicates();
              onClose();
            }}
          >
            只看本列重复值
          </button>
        </li>
      ) : null}
      {onForceType && typeForced ? (
        <li className="style-row">
          <button className="style-choice" onClick={() => { onForceType(null); onClose(); }}>
            恢复推断类型
          </button>
        </li>
      ) : null}
      {onForceType ? (
        <>
          <li className="menu-note">{typeOverrideLabel ?? "类型标记（仅显示）"}</li>
          <li className="style-row">
            <button className="style-choice" onClick={() => { onForceType("text"); onClose(); }}>
              标记为文本
            </button>
            <button className="style-choice" onClick={() => { onForceType("number"); onClose(); }}>
              标记为数字
            </button>
          </li>
        </>
      ) : null}
      {onCopyTop ? (
        <li className="style-row">
          <button
            className="style-choice"
            onClick={() => {
              onCopyTop();
              onClose();
            }}
          >
            复制频次前 10
          </button>
        </li>
      ) : null}
      {onCopyValues ? (
        <li className="style-row">
          <button
            className="style-choice"
            onClick={() => {
              onCopyValues();
              onClose();
            }}
          >
            复制本列取值
          </button>
        </li>
      ) : null}
      {onPeek ? (
        <li className="style-row">
          <button
            className="style-choice"
            onClick={() => {
              onPeek();
              onClose();
            }}
          >
            只看本列前 100 行
          </button>
        </li>
      ) : null}
      {onToggleBars ? (
        <li className="style-row">
          <button
            className="style-choice"
            onClick={() => {
              onToggleBars();
              onClose();
            }}
          >
            {barsHidden ? "显示本列数据条" : "隐藏本列数据条"}
          </button>
        </li>
      ) : null}
      {onWidthLock || onWidthReset ? (
        <li className="style-row">
          {onWidthLock ? (
            <button
              className="style-choice"
              onClick={() => {
                onWidthLock();
                onClose();
              }}
            >
              {widthLocked ? "已固定（重新锁定）" : "固定此列宽"}
            </button>
          ) : null}
          {onWidthReset ? (
            <button
              className="style-choice"
              onClick={() => {
                onWidthReset();
                onClose();
              }}
            >
              恢复自动宽度
            </button>
          ) : null}
        </li>
      ) : null}
      {onBatchStyle ? (
        <>
          <li className="menu-note">把当前样式复制到同类列</li>
          <li className="style-row">
            <button
              className="style-choice"
              onClick={() => {
                onBatchStyle("numeric");
                onClose();
              }}
            >
              所有数值列
            </button>
            <button
              className="style-choice"
              onClick={() => {
                onBatchStyle("text");
                onClose();
              }}
            >
              所有文本列
            </button>
          </li>
        </>
      ) : null}
      {error ? <li className="menu-note">{error}</li> : null}
    </ul>
  );
}
