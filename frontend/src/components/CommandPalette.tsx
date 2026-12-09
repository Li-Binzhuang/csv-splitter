import { useEffect, useMemo, useRef, useState } from "react";
import {
  fileCommands,
  filterCommands,
  paletteCommands,
  paletteGroup,
  paletteSummary,
  stepIndex,
} from "../lib/commandpalette";

interface Props {
  onRun: (id: string) => void;
  onClose: () => void;
  /** Sheets the palette can open by name, so a 40-file directory is searchable. */
  files?: readonly string[];
}

// Ctrl+K: type a few words, pick a command, press Enter. Every row is a real
// menu command, so the palette never offers something the menus cannot do.
export function CommandPalette({ onRun, onClose, files = [] }: Props) {
  const commands = useMemo(
    () => [...paletteCommands(), ...fileCommands(files)],
    [files],
  );
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const rows = useMemo(() => filterCommands(commands, query), [commands, query]);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    setIndex(0);
  }, [query]);

  const run = (id: string) => {
    onRun(id);
    onClose();
  };

  return (
    <div className="dialog-backdrop palette-backdrop" onClick={onClose}>
      <section
        className="command-palette"
        role="dialog"
        aria-label="命令面板"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="palette-head">
          <input
            ref={inputRef}
            className="palette-input"
            value={query}
            aria-label="搜索命令"
            placeholder="搜索命令：筛选 / 排序 / 快照 / 名称…"
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                onClose();
                return;
              }
              if (event.key === "ArrowDown" || event.key === "ArrowUp") {
                event.preventDefault();
                setIndex((current) => stepIndex(current, rows.length, event.key === "ArrowDown" ? 1 : -1));
                return;
              }
              if (event.key === "Enter") {
                event.preventDefault();
                const row = rows[index];
                if (row) run(row.id);
              }
            }}
          />
          <span className="palette-hint">Esc 关闭 · ↑↓ 选择 · Enter 执行</span>
        </header>

        <p className="palette-summary" aria-live="polite">
          {paletteSummary(commands.length, rows.length)}
        </p>

        {rows.length === 0 ? (
          <p className="hint">没有匹配的命令；换个词，或按 Esc 回到表格。</p>
        ) : (
          <ul className="palette-list" role="listbox" aria-label="命令">
            {rows.map((row, position) => (
              <li key={row.id} role="presentation">
                <button
                  role="option"
                  aria-selected={position === index}
                  className={position === index ? "palette-row active" : "palette-row"}
                  data-palette-row={row.id}
                  onMouseEnter={() => setIndex(position)}
                  onClick={() => run(row.id)}
                >
                  <span className="palette-label">
                    {row.label}
                    {row.kind === "dialog" ? <em> …</em> : null}
                  </span>
                  <span className="palette-group">{paletteGroup(row)}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
