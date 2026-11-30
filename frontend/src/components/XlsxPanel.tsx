import { useEffect, useState } from "react";
import { fileUrl, xlsxEdit, xlsxPreview, type XlsxPreview } from "../lib/api";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  onPathChange?: (path: string) => void;
}

// xlsx stays on the backend: /xlsx converts one worksheet window at a time and
// also lists the sheet tabs. The panel never parses a workbook itself.
export function XlsxPanel({ path, onPathChange }: Props) {
  const [sheets, setSheets] = useState<{ name: string; state: string }[]>([]);
  const [active, setActive] = useState("");
  const [previews, setPreviews] = useState<Record<string, XlsxPreview>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [mode, setMode] = useState<"add" | "rename" | "delete" | null>(null);
  const [name, setName] = useState("");

  const loadSheet = async (name: string, force = false) => {
    if (!name) return;
    if (!force && previews[name]) return;
    setBusy(true);
    setError("");
    try {
      const next = await xlsxPreview({ path, sheet: name, limit: 50 });
      setPreviews((current) => ({ ...current, [name]: next }));
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    let alive = true;
    setSheets([]);
    setActive("");
    setPreviews({});
    setError("");
    xlsxPreview({ path, limit: 50 })
      .then((first) => {
        if (!alive) return;
        const tabs = first.sheets ?? [];
        setSheets(tabs);
        const name = first.sheet ?? tabs[0]?.name ?? "";
        setActive(name);
        setPreviews(name ? { [name]: first } : {});
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  const mutate = async (action: "add" | "rename" | "delete") => {
    const value = name.trim();
    if (action !== "delete" && !value) return;
    setBusy(true);
    setError("");
    try {
      const result = await xlsxEdit({ path, action, sheet: active, value });
      setSheets(result.sheets);
      setPreviews({});
      setMode(null);
      setName("");
      if (result.path !== path) {
        onPathChange?.(result.path);
        return;
      }
      const next =
        action === "delete"
          ? result.sheets.find((sheet) => sheet.name !== active)?.name ?? ""
          : action === "rename"
            ? value
            : value;
      setActive(next);
      if (next) void loadSheet(next, true);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  const preview = previews[active] ?? null;

  return (
    <section className="xlsx-panel">
      <h2>工作簿</h2>
      <p className="hint">
        {path} — 由后端逐表转换；原始文件只读。切换标签不会串表。
      </p>
      <div className="xlsx-tabs" role="tablist">
        {sheets.map((sheet) => (
          <button
            key={sheet.name}
            role="tab"
            aria-selected={sheet.name === active}
            className={sheet.name === active ? "xlsx-tab active" : "xlsx-tab"}
            onClick={() => {
              setActive(sheet.name);
              void loadSheet(sheet.name);
            }}
          >
            {sheet.name}
            {sheet.state !== "visible" ? "（隐藏）" : ""}
          </button>
        ))}
        {sheets.length === 0 ? <span className="hint">没有读到工作表标签</span> : null}
      </div>
      <div className="report-controls">
        <button onClick={() => void loadSheet(active, true)} disabled={busy || !active}>
          刷新本表
        </button>
        <button onClick={() => { setMode("add"); setName(""); }} disabled={busy}>
          新增工作表…
        </button>
        <button onClick={() => { setMode("rename"); setName(active); }} disabled={busy || !active}>
          重命名…
        </button>
        <button onClick={() => { setMode("delete"); setName(""); }} disabled={busy || !active}>
          删除…
        </button>
        <a className="link-button" href={fileUrl(path)}>
          下载原始文件
        </a>
        {preview ? (
          <span className="matched">
            {preview.total.toLocaleString()} 行 · 窗口 {preview.limit}
            {active ? ` · ${active}` : ""}
          </span>
        ) : null}
        {busy ? <span className="hint">读取中…</span> : null}
      </div>

      {mode ? (
        <section className="xlsx-sheet-dialog">
          <strong>
            {mode === "add" ? "新增工作表" : mode === "rename" ? `重命名 ${active}` : `删除 ${active}`}
          </strong>
          {mode !== "delete" ? (
            <input
              autoFocus
              value={name}
              placeholder="工作表名称"
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") void mutate(mode);
              }}
            />
          ) : (
            <p className="hint">删除只影响派生副本，原始工作簿保持不变。</p>
          )}
          <div className="xlsx-sheet-dialog-actions">
            <button onClick={() => setMode(null)}>取消</button>
            <button className="primary" onClick={() => void mutate(mode)} disabled={busy || (mode !== "delete" && !name.trim())}>
              确定
            </button>
          </div>
        </section>
      ) : null}

      {error ? <div className="error">{error}</div> : null}

      {preview ? (
        <div className="grid-wrap">
          <table className="grid">
            <thead>
              <tr>
                <th className="row-number">#</th>
                {preview.columns.map((column) => (
                  <th key={column}>{column}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {preview.rows.map((row, index) => (
                <tr key={`${active}-${index}`}>
                  <td className="row-number">{index + 1}</td>
                  {row.map((cell, cellIndex) => (
                    <td key={cellIndex}>{cell}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <p className="hint">{sheets.length > 0 ? "选择上方工作表标签预览。" : "正在读取工作簿…"}</p>
      )}
    </section>
  );
}
