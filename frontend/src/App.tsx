import { useEffect, useMemo, useRef, useState } from "react";
import { DataTable, type CellEditRequest } from "./components/DataTable";
import { InsightsPanel } from "./components/InsightsPanel";
import { ChartBoard } from "./components/ChartBoard";
import { MergeSplitDialog } from "./components/MergeSplitDialog";
import { LookupDialog } from "./components/LookupDialog";
import { XlsxPanel } from "./components/XlsxPanel";
import { SheetPreviewPanel } from "./components/SheetPreviewPanel";
import { parseShareHash, type ShareView } from "./lib/shareview";
import {
  historyLabel,
  loadFormulaHistory,
  pushFormula,
  saveFormulaHistory,
  type FormulaHistoryMap,
} from "./lib/formulahistory";
import { ReportPanel } from "./components/ReportPanel";
import { StatsPanel } from "./components/StatsPanel";
import { ValidatePanel } from "./components/ValidatePanel";
import { BookPanel } from "./components/BookPanel";
import { CatalogPanel } from "./components/CatalogPanel";
import { HelpOverlay } from "./components/HelpOverlay";
import { MenuBar } from "./components/MenuBar";
import { WorkTabs } from "./components/WorkTabs";
import { isCloseKey, isHelpKey } from "./lib/shortcuts";
import {
  activateTab,
  closeTab,
  loadTabs,
  openTab,
  pruneTabs,
  saveTabs,
  type WorkTab,
} from "./lib/worktabs";
import { apiBase, book, evaluateFormula, exportUrl, health, listFiles, setApiBase, type BookResponse } from "./lib/api";
import { cellAddress, parseAddress } from "./lib/grid";
import { loadRecent, pushRecent, saveRecent, type RecentEntry } from "./lib/recent";
import { pickStartFile } from "./lib/startup";
import {
  applyTheme,
  loadTheme,
  resolveTheme,
  saveTheme,
  type ThemePreference,
} from "./lib/theme";

type Drawer = "stats" | "insights" | "preview" | "report" | "validate" | "xlsx" | "catalog" | null;

export function App() {
  const [base, setBase] = useState(apiBase());
  const [status, setStatus] = useState("checking csvx serve…");
  const [files, setFiles] = useState<string[]>([]);
  // The tab strip is one state object — the open tabs plus the active path — so an
  // open, a switch and a close always update together and cannot disagree.
  const [strip, setStrip] = useState<{ tabs: WorkTab[]; active: string }>(() => ({
    tabs: loadTabs(),
    active: "",
  }));
  const tabs = strip.tabs;
  const file = strip.active;
  const [landing, setLanding] = useState(false);
  const [shared, setShared] = useState<ShareView | null>(() =>
    parseShareHash(globalThis.location?.hash ?? ""),
  );
  const [dir, setDir] = useState(".");
  const [recent, setRecent] = useState<RecentEntry[]>([]);
  const [theme, setTheme] = useState<ThemePreference>("system");
  const [helpOpen, setHelpOpen] = useState(false);
  const [drawer, setDrawer] = useState<Drawer>(null);
  const [compare, setCompare] = useState("");
  const [mergeOpen, setMergeOpen] = useState(false);
  const [lookupOpen, setLookupOpen] = useState(false);
  const [sheets, setSheets] = useState<BookResponse["sheets"]>([]);
  const [active, setActive] = useState<{ row: number; col: number; value: string } | null>(null);
  const [formula, setFormula] = useState("");
  const [formulaStatus, setFormulaStatus] = useState("");
  const [formulaHistory, setFormulaHistory] = useState<string[]>([]);
  const [evaluatedFormula, setEvaluatedFormula] = useState<string | null>(null);
  const [filesLoaded, setFilesLoaded] = useState(false);
  const [loadingError, setLoadingError] = useState("");
  const [commitCell, setCommitCell] = useState<CellEditRequest | null>(null);
  const nonce = useRef(0);
  const commands = useRef<Record<string, (arg?: string) => void> | null>(null);

  useEffect(() => {
    const preference = loadTheme();
    setTheme(preference);
    const query = globalThis.matchMedia?.("(prefers-color-scheme: dark)");
    const apply = () => applyTheme(resolveTheme(preference, query?.matches ?? false));
    apply();
    query?.addEventListener?.("change", apply);
    return () => query?.removeEventListener?.("change", apply);
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const typing =
        target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement ||
        target?.isContentEditable;
      if (isHelpKey(event.key) && !typing) {
        event.preventDefault();
        setHelpOpen(true);
      }
      if (isCloseKey(event.key) && helpOpen) setHelpOpen(false);
    };
    globalThis.addEventListener?.("keydown", onKey);
    return () => globalThis.removeEventListener?.("keydown", onKey);
  }, [helpOpen]);

  const pickTheme = (preference: ThemePreference) => {
    setTheme(preference);
    saveTheme(preference);
    const query = globalThis.matchMedia?.("(prefers-color-scheme: dark)");
    applyTheme(resolveTheme(preference, query?.matches ?? false));
  };

  useEffect(() => {
    setRecent(loadRecent());
  }, []);

  useEffect(() => {
    setFormulaHistory(loadFormulaHistory()[file] ?? []);
  }, [file]);

  const rememberFormula = (expr: string) => {
    const map: FormulaHistoryMap = loadFormulaHistory();
    const next = pushFormula(map[file] ?? [], expr);
    map[file] = next;
    saveFormulaHistory(map);
    setFormulaHistory(next);
  };

  const openFile = (path: string, fromDir: string) => {
    setLanding(false);
    setDir(fromDir);
    setStrip((current) => ({
      tabs: openTab(current.tabs, { path, dir: fromDir }),
      active: path,
    }));
    const next = pushRecent(recent, { path, dir: fromDir });
    setRecent(next);
    saveRecent(next);
  };

  // One tab per open workbook: the strip is the single place to switch files, so
  // every open/close path goes through these two handlers.
  const activateWorkTab = (path: string) => {
    const target = tabs.find((tab) => tab.path === path);
    if (!target) return;
    setLanding(false);
    if (target.dir !== dir) setDir(target.dir);
    setStrip((current) => ({
      tabs: current.tabs,
      active: activateTab(current.tabs, path, current.active),
    }));
  };

  const closeWorkTab = (path: string) => {
    const closingLast = tabs.length === 1 && tabs[0]?.path === path;
    setStrip((current) => {
      const result = closeTab(current.tabs, path, current.active);
      return { tabs: result.tabs, active: result.active };
    });
    if (closingLast) setLanding(true);
  };

  // A cell selection describes one sheet: switching or closing a tab clears the
  // selection and the formula draft so nothing from the old workbook lingers.
  useEffect(() => {
    setActive(null);
    setFormula("");
    setFormulaStatus("");
    setEvaluatedFormula(null);
  }, [file]);

  useEffect(() => {
    let alive = true;
    health()
      .then((result) => {
        if (alive) setStatus(result.ok ? "serve ok" : "serve replied without ok");
      })
      .catch((problem: unknown) => {
        if (alive) setStatus(String(problem));
      });
    return () => {
      alive = false;
    };
  }, [base]);

  useEffect(() => {
    setFilesLoaded(false);
    setLoadingError("");
    listFiles(dir)
      .then((result) => {
        setFiles(result.files.map((entry) => entry.path));
        setFilesLoaded(true);
      })
      .catch((problem: unknown) => {
        setFiles([]);
        setFilesLoaded(true);
        setLoadingError(String(problem));
      });
    book(dir)
      .then((result) => setSheets(result.sheets))
      .catch(() => setSheets([]));
  }, [dir]);

  // The strip survives a reload, but a file that left the served folder must not
  // leave a dead tab behind — prune only tabs belonging to the folder we listed.
  useEffect(() => {
    saveTabs(tabs);
  }, [tabs]);

  useEffect(() => {
    if (!filesLoaded) return;
    setStrip((current) => {
      const pruned = pruneTabs(current.tabs, files, dir);
      return pruned.length === current.tabs.length ? current : { ...current, tabs: pruned };
    });
  }, [filesLoaded, files, dir]);

  // Grid-first: land on a table instead of an empty picker. Prefer the last file,
  // then a big sheet the serve already mounts, then whatever the folder has.
  useEffect(() => {
    if (file || files.length === 0 || landing) return;
    if (shared) {
      if (files.includes(shared.path)) {
        openFile(shared.path, dir);
        return;
      }
      setShared(null);
    }
    const pick = pickStartFile(files, recent, dir);
    if (pick) openFile(pick, dir);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [files, file, dir, recent, landing]);

  const address = useMemo(
    () => (active ? cellAddress(active.row, active.col) : ""),
    [active],
  );

  const reportActive = (next: { row: number; col: number; column: string; value: string }) => {
    setActive({ row: next.row, col: next.col, value: next.value });
    setFormula(next.value);
  };

  const submitFormula = () => {
    if (!active) return;
    const target = parseAddress(address);
    if (!target) return;
    const text = formula.trim();
    if (text.startsWith("=") && text.length > 1) {
      setFormulaStatus("计算中…");
      evaluateFormula(file, text, target.row + 1)
        .then((result) => {
          rememberFormula(text);
          setEvaluatedFormula(text);
          setFormula(result.value);
          setFormulaStatus(`= ${result.value}（预览；确认后应用）`);
          nonce.current += 1;
          setCommitCell({
            row: target.row,
            col: target.col,
            value: result.value,
            nonce: nonce.current,
          });
        })
        .catch((problem: unknown) => {
          setFormulaStatus(`公式错误：${String(problem)}`);
        });
      return;
    }
    setFormulaStatus("");
    nonce.current += 1;
    setCommitCell({ row: target.row, col: target.col, value: formula, nonce: nonce.current });
  };

  const runCommand = (id: string) => {
    if (id === "merge-split") {
      setMergeOpen(true);
      return;
    }
    if (id === "lookup") {
      setLookupOpen(true);
      return;
    }
    if (id === "open") {
      setDrawer("catalog");
      return;
    }
    if (id.startsWith("export-")) {
      const format = id.slice("export-".length) as "csv" | "xlsx" | "json" | "ndjson";
      if (file) window.open(exportUrl(file, { limit: 100_000, format }), "_blank");
      return;
    }
    if (id === "theme") {
      pickTheme(theme === "dark" ? "light" : "dark");
      return;
    }
    if (["stats", "validate", "report", "xlsx", "preview", "api"].includes(id)) {
      setDrawer(id === "api" ? "catalog" : (id as Drawer));
      return;
    }
    commands.current?.[id]?.();
  };

  const panels: { id: Exclude<Drawer, null>; label: string }[] = [
    { id: "stats", label: "profiles" },
    { id: "insights", label: "insights" },
    { id: "preview", label: "sheet preview" },
    { id: "report", label: "report" },
    { id: "validate", label: "validate" },
    { id: "xlsx", label: "xlsx" },
    { id: "catalog", label: "api" },
  ];

  return (
    <main className="app grid-first">
      <header className="topbar">
        <h1>csvx</h1>
        <MenuBar onCommand={runCommand} />
        <select
          value={file}
          onChange={(event) => openFile(event.target.value, dir)}
          title="打开另一个表格（会在顶部新增一个标签）"
          aria-label="打开表格"
        >
          {files.map((entry) => (
            <option key={entry} value={entry}>
              {entry}
            </option>
          ))}
          {file && !files.includes(file) ? <option value={file}>{file}</option> : null}
        </select>
        <input
          className="dir-input"
          value={dir}
          onChange={(event) => setDir(event.target.value)}
          size={12}
          title="served folder"
        />
        <span className={status === "serve ok" ? "status ok" : "status"}>{status}</span>
        <input
          className="base-input"
          value={base}
          onChange={(event) => setBase(event.target.value)}
          onBlur={() => {
            setApiBase(base);
            setStatus("reconnecting…");
            health()
              .then(() => setStatus("serve ok"))
              .catch((problem: unknown) => setStatus(String(problem)));
          }}
          size={22}
          title="serve base"
        />
        <select
          value={theme}
          onChange={(event) => pickTheme(event.target.value as ThemePreference)}
          title="theme"
        >
          <option value="system">system</option>
          <option value="light">light</option>
          <option value="dark">dark</option>
        </select>
        <select
          value={compare}
          onChange={(event) => setCompare(event.target.value)}
          title="compare against another file"
        >
          <option value="">compare: none</option>
          {files.filter((entry) => entry !== file).map((entry) => (
            <option key={entry} value={entry}>
              compare: {entry}
            </option>
          ))}
        </select>
        <nav className="drawer-buttons">
          {panels.map((panel) => (
            <button
              key={panel.id}
              className={drawer === panel.id ? "chip active" : "chip"}
              onClick={() => setDrawer(drawer === panel.id ? null : panel.id)}
            >
              {panel.label}
            </button>
          ))}
        </nav>
      </header>

      <WorkTabs
        tabs={tabs}
        active={file}
        onActivate={activateWorkTab}
        onClose={closeWorkTab}
      />

      <div className="formula-bar">
        <input
          className="name-box"
          value={address}
          readOnly
          title="selected cell"
        />
        <span className="fx">fx</span>
        <select
          className="formula-history"
          value=""
          onChange={(event) => {
            const index = Number(event.target.value);
            const entry = formulaHistory[index];
            if (entry) {
              setFormula(entry);
              setFormulaStatus(`已载入：${entry}`);
            }
          }}
          disabled={!active || formulaHistory.length === 0}
          title="recent formulas for this sheet"
        >
          <option value="">{formulaHistory.length === 0 ? "最近公式" : "最近公式…"}</option>
          {formulaHistory.map((entry, index) => (
            <option key={`${entry}-${index}`} value={index}>
              {historyLabel(entry)}
            </option>
          ))}
        </select>
        <input
          className="formula-input"
          value={formula}
          onChange={(event) => setFormula(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              submitFormula();
            }
          }}
          placeholder={active ? "edit the cell and press Enter (preview → apply)" : "select a cell"}
          disabled={!active}
        />
        <button onClick={submitFormula} disabled={!active}>
          {formula.trim().startsWith("=") ? "计算并预览" : "preview edit"}
        </button>
        {evaluatedFormula ? (
          <button
            className="button-link"
            onClick={() => commands.current?.["formula-column"]?.(evaluatedFormula)}
            title="把这条公式交给后端，新增一整列计算结果"
          >
            应用到整列…
          </button>
        ) : null}
      </div>
      {formulaStatus ? <div className="formula-status">{formulaStatus}</div> : null}

      <div className={drawer ? "workspace with-drawer" : "workspace"}>
        <section className="grid-area">
          {file ? (
            /\.xlsx$/i.test(file) ? (
              <XlsxPanel path={file} onPathChange={(next) => openFile(next, dir)} />
            ) : (
              <>
                <ChartBoard
                  path={file}
                  onDrill={(column, value) =>
                    commands.current?.["chart-drill"]?.(
                      JSON.stringify({ column, value }),
                    )
                  }
                  onHighlight={(column, value) =>
                    commands.current?.["chart-highlight"]?.(
                      JSON.stringify({ column, value }),
                    )
                  }
                />
                <DataTable
                  key={file}
                  path={file}
                  initialQuery={
                    shared && shared.path === file
                      ? { where: shared.where, order: shared.order }
                      : undefined
                  }
                  onActive={reportActive}
                  commitCell={commitCell}
                  commands={commands}
                  onOpenFile={(next) => openFile(next, dir)}
                />
                {compare && compare !== file ? (
                  <div className="compare-strip">
                    <span className="recent-label">{compare}</span>
                    <DataTable path={compare} />
                  </div>
                ) : null}
              </>
            )
          ) : filesLoaded ? (
            <div className="empty-landing">
              <p className="hint">
                {loadingError
                  ? `无法读取目录：${loadingError}`
                  : files.length === 0
                    ? "这个文件夹里没有 csv/tsv 文件——请在右上角换一个目录。"
                    : landing
                      ? "标签已全部关闭——用上方的文件下拉或「文件 → 打开表格」重新打开。"
                      : "正在自动打开文件…"}
              </p>
              {files.length > 0 ? (
                <button
                  className="button-link"
                  onClick={() => openFile(pickStartFile(files, recent, dir) ?? files[0], dir)}
                >
                  {landing ? "重新打开最近的文件" : "打开第一个文件"}
                </button>
              ) : null}
            </div>
          ) : (
            <div className="skeleton-grid" aria-label="loading the table">
              <div className="skeleton-header" />
              {Array.from({ length: 14 }, (_, index) => (
                <div key={index} className="skeleton-row" />
              ))}
            </div>
          )}
        </section>
        {drawer ? (
          <aside className="side-drawer">
            <header className="section-head">
              <h2>{panels.find((panel) => panel.id === drawer)?.label}</h2>
              <button className="link-button" onClick={() => setDrawer(null)}>
                close
              </button>
            </header>
            {drawer === "stats" && file ? (
              <StatsPanel path={file} onAction={(id, value) => commands.current?.[id]?.(value)} />
            ) : null}
            {drawer === "insights" && file ? <InsightsPanel path={file} /> : null}
            {drawer === "preview" && file ? (
              <SheetPreviewPanel path={file} sheets={sheets} onOpen={(name) => openFile(name, dir)} />
            ) : null}
            {drawer === "report" && file ? <ReportPanel path={file} /> : null}
            {drawer === "validate" && file ? <ValidatePanel path={file} /> : null}
            {drawer === "xlsx" && file ? <XlsxPanel path={file} onPathChange={(next) => openFile(next, dir)} /> : null}
            {drawer === "catalog" ? (
              <>
                <CatalogPanel />
                <BookPanel onOpen={(name) => openFile(name, dir)} />
              </>
            ) : null}
          </aside>
        ) : null}
      </div>

      <footer
        className="sheet-tabs"
        title="这个目录里的表格；点一个会在顶部为它打开一个标签"
      >
        <span className="recent-label">目录</span>
        {(sheets.length > 0 ? sheets : []).map((sheet) => (
          <button
            key={sheet.path}
            className={sheet.path === file ? "tab active" : "tab"}
            onClick={() => openFile(sheet.path, dir)}
            title={`${sheet.rows ?? "?"} rows · ${sheet.columns ?? "?"} columns`}
          >
            {sheet.name}
          </button>
        ))}
        {sheets.length === 0 ? <span className="hint">no sheets in this folder</span> : null}
      </footer>

      {mergeOpen && file ? (
        <MergeSplitDialog
          path={file}
          files={files}
          onClose={() => setMergeOpen(false)}
          onOpenFile={(next) => {
            setMergeOpen(false);
            openFile(next, dir);
          }}
        />
      ) : null}
      {lookupOpen && file ? (
        <LookupDialog
          path={file}
          files={files}
          onClose={() => setLookupOpen(false)}
          onOpenFile={(next) => {
            setLookupOpen(false);
            openFile(next, dir);
          }}
        />
      ) : null}
      {helpOpen ? <HelpOverlay onClose={() => setHelpOpen(false)} /> : null}
    </main>
  );
}
