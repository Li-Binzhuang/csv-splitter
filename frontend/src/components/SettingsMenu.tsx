import { SETTINGS_GROUPS } from "../lib/settingsgroups";
import { useEffect, useRef, useState } from "react";
import type { ThemePreference } from "../lib/theme";

interface Props {
  status: string;
  base: string;
  onBase: (value: string) => void;
  dir: string;
  onDir: (value: string) => void;
  /** Changes when the landing screen asks for the panel; 0 means "not asked". */
  openSignal?: number;
  files: string[];
  file: string;
  onOpen: (path: string) => void;
  compare: string;
  onCompare: (path: string) => void;
  theme: ThemePreference;
  onTheme: (theme: ThemePreference) => void;
  onReconnect: () => void;
}

// One gear for everything that is a setting rather than a daily tool: the served
// folder, the API address, the compare file and the theme. The top bar keeps a
// single status dot next to it, so nothing wraps.
export function SettingsMenu({
  status,
  base,
  onBase,
  dir,
  onDir,
  openSignal = 0,
  files,
  file,
  onOpen,
  compare,
  onCompare,
  theme,
  onTheme,
  onReconnect,
}: Props) {
  const lastSignal = useRef(0);
  const [open, setOpen] = useState(false);
  // The landing screen points here: "换一个目录" has to open the panel that holds it.
  useEffect(() => {
    if (openSignal && openSignal !== lastSignal.current) {
      lastSignal.current = openSignal;
      setOpen(true);
      // The panel was opened *for* the folder field — land the caret there instead of leaving the reader to find it.
      requestAnimationFrame(() => folderRef.current?.focus());
    }
  }, [openSignal]);
  const folderRef = useRef<HTMLInputElement | null>(null);
  const boxRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (event: MouseEvent) => {
      if (boxRef.current && !boxRef.current.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);


  /** One row of the panel, chosen by its label — the group model owns the order. */
  const renderRow = (row: string) => {
    switch (row) {
      case "服务状态":
        return (
          <label className="settings-row" key={row}>
            <span>服务状态</span>
            <span className={status === "serve ok" ? "status ok" : "status"}>{status}</span>
          </label>
        );
      case "服务地址":
        return (
          <label className="settings-row" key={row}>
            <span>服务地址</span>
            <input
              value={base}
              size={20}
              onChange={(event) => onBase(event.target.value)}
              onBlur={onReconnect}
            />
          </label>
        );
      case "服务目录":
        return (
          <label className="settings-row" key={row}>
            <span>服务目录</span>
            <input
              ref={folderRef}
              value={dir}
              size={10}
              aria-label="服务目录"
              onChange={(event) => onDir(event.target.value)}
            />
          </label>
        );
      case "打开表格":
        return (
          <label className="settings-row" key={row}>
            <span>打开表格</span>
            <select value={file} onChange={(event) => onOpen(event.target.value)}>
              {files.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
              {file && !files.includes(file) ? <option value={file}>{file}</option> : null}
            </select>
          </label>
        );
      case "对比文件":
        return (
          <label className="settings-row" key={row}>
            <span>对比文件</span>
            <select value={compare} onChange={(event) => onCompare(event.target.value)}>
              <option value="">不对比</option>
              {files
                .filter((entry) => entry !== file)
                .map((entry) => (
                  <option key={entry} value={entry}>
                    {entry}
                  </option>
                ))}
            </select>
          </label>
        );
      case "主题":
        return (
          <label className="settings-row" key={row}>
            <span>主题</span>
            <select value={theme} onChange={(event) => onTheme(event.target.value as ThemePreference)}>
              <option value="system">跟随系统</option>
              <option value="light">浅色</option>
              <option value="dark">深色</option>
            </select>
          </label>
        );
      default:
        return null;
    }
  };

  return (
    <div className="settings" ref={boxRef}>
      <button
        className={open ? "settings-button open" : "settings-button"}
        aria-label="设置"
        aria-expanded={open}
        title="设置：主题、服务地址、目录、对比文件"
        onClick={() => setOpen((value) => !value)}
      >
        ⚙
      </button>
      {open ? (
        <div className="settings-panel" role="dialog" aria-label="设置">
          {SETTINGS_GROUPS.map((group) => (
            <section className="settings-group" key={group.id} data-group={group.id}>
              <h3>{group.label}</h3>
              <p className="hint">{group.note}</p>
              {group.rows.map((row) => renderRow(row))}
            </section>
          ))}
        </div>
      ) : null}
    </div>
  );
}
