import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { DataTable, type CellEditRequest } from "./components/DataTable";
import { exportCapHint, exportHintLabel, type ExportHint } from "./lib/exportpreview";
import { sheetPathInRoot } from "./lib/sourceencoding";
import { landingPlan } from "./lib/firstscreen";
import { serveInvocation, serveStartedHint } from "./lib/servecommand";
import { closeGuard } from "./lib/closeguard";
import { escapeClosesDrawer, showsScrim } from "./lib/overlayclose";
import { focusOnOpen, preferredFocusIndex, restoreOnClose, trapNext } from "./lib/focustrap";
import { drawerOverlays } from "./lib/drawerlayout";
import { DialogKeys } from "./components/DialogKeys";
import { loadDrawerWidth, resetDrawerWidth, resizeFromDrag, saveDrawerWidth } from "./lib/drawerwidth";
import { verticalCue } from "./lib/scrollcue";
import { EXPORT_LIMIT } from "./lib/filteredexport";
import { forgetSheet } from "./lib/sheetstate";
import { InsightsPanel } from "./components/InsightsPanel";
import { ChartBoard } from "./components/ChartBoard";
import { MergeSplitDialog } from "./components/MergeSplitDialog";
import { FolderHealthDialog } from "./components/FolderHealthDialog";
import { HistoryDialog } from "./components/HistoryDialog";
import { FootprintDialog } from "./components/FootprintDialog";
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
import { CommandPalette } from "./components/CommandPalette";
import { openedFile } from "./lib/commandpalette";
import { MenuBar } from "./components/MenuBar";
import { SettingsMenu } from "./components/SettingsMenu";
import { WorkTabs } from "./components/WorkTabs";
import { PANELS, QUICK_TOOLS } from "./lib/menus";
import { isCloseKey, isHelpKey, isPaletteKey } from "./lib/shortcuts";
import {
  activateTab,
  closeTab,
  loadTabs,
  openTab,
  pruneTabs,
  saveTabs,
  type WorkTab,
} from "./lib/worktabs";
import { apiBase, appPage, appPageBeaconUrl, appStatus, book, createSample, evaluateFormula, exportUrl, health, listFiles, setApiBase, switchAppFolder, type BookResponse } from "./lib/api";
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

/** The quick bar's 导出 dropdown: every export path stays one click away. */
const EXPORT_ITEMS = [
  { id: "export-csv", label: "导出 CSV" },
  { id: "export-tsv", label: "导出 TSV" },
  { id: "export-csv-gbk", label: "导出 CSV（GBK）" },
  { id: "export-xlsx", label: "导出 xlsx" },
  { id: "export-json", label: "导出 JSON" },
  { id: "export-ndjson", label: "导出 NDJSON" },
  { id: "export-preview", label: "导出预览…" },
  { id: "export-columns", label: "导出列…" },
  { id: "export-bundle", label: "导出视图 ZIP…" },
];

/** The two file exports say how many rows they will write; the rest stay plain. */
const ROW_COUNTED = new Set(["export-csv", "export-tsv", "export-csv-gbk", "export-xlsx"]);

export function App() {
  const [base, setBase] = useState(apiBase());
  const [status, setStatus] = useState("checking csvx serve…");
  const [appMode, setAppMode] = useState(false);
  const [switchingFolder, setSwitchingFolder] = useState(false);
  const [switchNotice, setSwitchNotice] = useState("");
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
  // Bumped when the landing screen asks for the settings panel (directory field).
  const [settingsSignal, setSettingsSignal] = useState(0);
  // One width for seven panels: drag the edge once, and it stays where you put it.
  const [drawerWidth, setDrawerWidth] = useState(() => loadDrawerWidth());
  const [drawerCue, setDrawerCue] = useState<{ below: boolean; above: boolean; hint: string }>({
    below: false,
    above: false,
    hint: "",
  });
  const drawerDrag = useRef<{ startX: number; startWidth: number } | null>(null);
  const [exportOpen, setExportOpen] = useState(false);
  // How many rows the active view would export; the 导出 dropdown labels itself with it.
  const [gridRows, setGridRows] = useState<ExportHint | null>(null);
  // Closing a tab with staged edits would drop them silently: the first × warns, the
  // second one (within the window) discards.
  // Reported by the table, but the close guard reads the mark (which carries the same
  // number) so there is one source for "how many edits are still unwritten".
  const [, setStagedEdits] = useState(0);

  // Stable identity: the grid reports through an effect, so a fresh function every
  // render would loop (report → render → report …).
  const reportRows = useCallback((info: { rows: number; exact: boolean }) => {
    setGridRows((prev) =>
      prev && prev.rows === info.rows && prev.exact === info.exact
        ? prev
        : { rows: info.rows, exact: info.exact, limit: EXPORT_LIMIT },
    );
  }, []);
  const [shared, setShared] = useState<ShareView | null>(() =>
    parseShareHash(globalThis.location?.hash ?? ""),
  );
  const [dir, setDir] = useState(".");
  const [recent, setRecent] = useState<RecentEntry[]>([]);
  const [theme, setTheme] = useState<ThemePreference>("system");
  const [helpOpen, setHelpOpen] = useState(false);
  // 目录级体检：一个目录十几张表，先看哪三张。
  const [folderHealthOpen, setFolderHealthOpen] = useState(false);
  // 编辑历史：这半小时我改了哪几格，以及「退回到某一条之前」。
  const [historyOpen, setHistoryOpen] = useState(false);
  // 「csvx 在这个目录里留下了什么」：只列清单，不删。
  const [footprintOpen, setFootprintOpen] = useState(false);
  // Opened from an empty table: start on the help for that situation.
  const [helpQuery, setHelpQuery] = useState("");
  // What each open tab has behind it: a filter, an order, unwritten edits.
  const [tabMarks, setTabMarks] = useState<
    Record<string, { label: string; title: string; staged?: number }>
  >({});
  // A tab with unwritten edits asks before it disappears.
  const [closeAsk, setCloseAsk] = useState<string | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [drawer, setDrawer] = useState<Drawer>(null);
  // The drawer only floats below this width; the scrim and Escape follow the same number.
  const [viewportWidth, setViewportWidth] = useState(() =>
    typeof window === "undefined" ? 1280 : window.innerWidth,
  );
  const [compare, setCompare] = useState("");
  const [mergeOpen, setMergeOpen] = useState(false);
  const [lookupOpen, setLookupOpen] = useState(false);
  const [sheets, setSheets] = useState<BookResponse["sheets"]>([]);
  // `/book` reports absolute paths; the API only accepts paths relative to this root.
  const [bookRoot, setBookRoot] = useState("");
  const [active, setActive] = useState<{ row: number; col: number; value: string } | null>(null);
  const [formula, setFormula] = useState("");
  const [formulaStatus, setFormulaStatus] = useState("");
  const [formulaHistory, setFormulaHistory] = useState<string[]>([]);
  const [evaluatedFormula, setEvaluatedFormula] = useState<string | null>(null);
  const [filesLoaded, setFilesLoaded] = useState(false);
  // Whether the serve command was copied, so the button can say it did something.
  const [copyState, setCopyState] = useState<"idle" | "copied" | "failed">("idle");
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
      if (isPaletteKey(event.key, event) && !typing) {
        event.preventDefault();
        setPaletteOpen(true);
      }
      if (isCloseKey(event.key) && paletteOpen) setPaletteOpen(false);
    };
    globalThis.addEventListener?.("keydown", onKey);
    return () => globalThis.removeEventListener?.("keydown", onKey);
  }, [helpOpen, paletteOpen]);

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

  // 打开某张表时就要套上的筛选子句（「只看没匹配的 N 行」）。走 `initialQuery` 而不是事后叫命令：
  // 表格按 `key={file}` 重新挂载，事后调用会落到旧实例上——实测点完按钮、表也开了，却仍是全表。
  const [pendingFilter, setPendingFilter] = useState<{ file: string; clause: string } | null>(null);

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
    // Exactly one guard for closing a tab: the dialog on ×. A second, two-click guard used
    // to live here and it silently swallowed the dialog's confirmation (R1550).

    const closingLast = tabs.length === 1 && tabs[0]?.path === path;
    setStrip((current) => {
      const result = closeTab(current.tabs, path, current.active);
      return { tabs: result.tabs, active: result.active };
    });
    if (closingLast) setLanding(true);
    // The sheet's view, lock and view history belong to that sheet: closing the tab
    // takes them with it instead of leaving them in localStorage forever.
    forgetSheet(path);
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
    if (!appMode) return;
    const id =
      typeof globalThis.crypto?.randomUUID === "function"
        ? globalThis.crypto.randomUUID()
        : `page-${Date.now()}-${Math.random().toString(36).slice(2)}`;
    void appPage("open", id).catch(() => {
      // The page may be closing already; the server has no presence to retire.
    });
    let sent = false;
    const onHide = () => {
      if (sent) return;
      sent = true;
      const url = appPageBeaconUrl("close", id);
      if (navigator.sendBeacon?.(url)) return;
      void fetch(url, { method: "POST", keepalive: true }).catch(() => {});
    };
    globalThis.addEventListener?.("pagehide", onHide);
    return () => {
      globalThis.removeEventListener?.("pagehide", onHide);
      onHide();
    };
  }, [appMode, base]);

  useEffect(() => {
    let alive = true;
    appStatus()
      .then((result) => {
        if (alive) setAppMode(Boolean(result.app));
      })
      .catch(() => {
        if (alive) setAppMode(false);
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
      .then((result) => {
        setSheets(result.sheets);
        setBookRoot(result.root ?? "");
      })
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

  // The cue must also appear when a panel opens already-too-tall, not only after a scroll.
  useEffect(() => {
    if (!drawer) return;
    const measure = () => {
      const node = document.querySelector(".side-drawer");
      if (node) setDrawerCue(verticalCue(node.scrollTop, node.clientHeight, node.scrollHeight));
    };
    measure();
    const timer = window.setTimeout(measure, 400);
    return () => window.clearTimeout(timer);
  }, [drawer, drawerWidth]);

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
    setExportOpen(false);
    const file = openedFile(id);
    if (file) {
      setPaletteOpen(false);
      openFile(file, dir);
      return;
    }
    if (id === "palette") {
      setPaletteOpen(true);
      return;
    }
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
    if (id === "help") {
      setHelpOpen(true);
      return;
    }
    if (id === "history") {
      setHistoryOpen(true);
      return;
    }
    if (id === "folder-health") {
      setFolderHealthOpen(true);
      return;
    }
    if (id === "footprint") {
      setFootprintOpen(true);
      return;
    }
    if (id.startsWith("panel:")) {
      const panel = id.slice("panel:".length) as Exclude<Drawer, null>;
      setDrawer((current) => (current === panel ? null : panel));
      return;
    }
    if (id === "export-preview" || id === "export-columns" || id === "export-bundle") {
      commands.current?.[id]?.();
      return;
    }
    if (id.startsWith("export-")) {
      // The table owns the live filter/order, so it builds the URL; the generic path
      // below is only the fallback for an export with no table mounted.
      const scoped = commands.current?.[id];
      if (scoped) {
        scoped();
        return;
      }
      const format = id.slice("export-".length) as "csv" | "xlsx" | "json" | "ndjson";
      if (file) window.open(exportUrl(file, { limit: 100_000, format }), "_blank");
      return;
    }
    if (id === "theme") {
      pickTheme(theme === "dark" ? "light" : "dark");
      return;
    }
    commands.current?.[id]?.();
  };

  useEffect(() => {
    const onResize = () => setViewportWidth(window.innerWidth);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  // Opening the floating drawer hands it the keyboard; closing gives focus back to where it
  // was. On a wide screen the drawer shares the row, so nothing is stolen.
  useEffect(() => {
    if (!drawer) return;
    const panel = document.querySelector<HTMLElement>(".side-drawer");
    if (!panel) return;
    const before = document.activeElement as HTMLElement | null;
    if (focusOnOpen(drawerOverlays(window.innerWidth), Boolean(before && panel.contains(before)))) {
      const focusable = Array.from(
        panel.querySelectorAll<HTMLElement>(
          'button, input, select, textarea, a[href], [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((node) => !node.hasAttribute("disabled"));
      const header = panel.querySelector<HTMLElement>(".section-head");
      const index = preferredFocusIndex(focusable.map((node) => ({ header: Boolean(header?.contains(node)) })));
      if (index >= 0) focusable[index]?.focus();
    }
    return () => {
      if (!restoreOnClose(Boolean(before))) return;
      // The opener may have unmounted meanwhile (a menu closing, say); focus() on a detached
      // node is a no-op, so ask the document whether it is still there.
      if (before && document.contains(before)) before.focus();
    };
  }, [drawer]);

  // While the drawer floats it keeps the keyboard: Tab wraps inside instead of jumping to
  // the menus of the table it is covering.
  useEffect(() => {
    if (!drawer) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Tab") return;
      // Read the live width instead of a React value: the trap must match what CSS did.
      if (!drawerOverlays(window.innerWidth)) return;
      const panel = document.querySelector(".side-drawer");
      if (!panel) return;
      const items = Array.from(
        panel.querySelectorAll<HTMLElement>(
          'button, input, select, textarea, a[href], [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((el) => !el.hasAttribute("disabled") && el.offsetParent !== null);
      const next = trapNext({
        overlay: true,
        count: items.length,
        index: items.indexOf(document.activeElement as HTMLElement),
        backwards: event.shiftKey,
      });
      if (next === null) return;
      event.preventDefault();
      items[next]?.focus();
    };
    document.addEventListener("keydown", onKey, true);
    return () => document.removeEventListener("keydown", onKey, true);
  }, [drawer]);

  // Escape closes a floating drawer — but never the dialog that sits on top of it.
  useEffect(() => {
    if (!drawer) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      const dialogOpen = Boolean(
        document.querySelector(".dialog-backdrop, .help-backdrop, .command-palette, .context-menu"),
      );
      if (!escapeClosesDrawer({ overlay: drawerOverlays(viewportWidth), dialogOpen })) return;
      setDrawer(null);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [drawer, viewportWidth]);

  // The export dropdown closes like a menu: Escape or a click anywhere outside.
  useEffect(() => {
    if (!exportOpen) return;
    const onDown = () => setExportOpen(false);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setExportOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [exportOpen]);

  return (
    <main className="app grid-first">
      {/* Row 1: the seven menus, a status dot and one settings gear. */}
      <div className="menubar-row">
        <h1 className="app-title">csvx</h1>
        <MenuBar onCommand={runCommand} />
        <div className="head-right">
          {/* Ctrl+K opens this, but nobody discovers a keyboard shortcut by accident. */}
          <button
            className="palette-button"
            title="搜索命令（Ctrl+K）：所有菜单命令都在这里，打字就能找到"
            onClick={() => setPaletteOpen(true)}
          >
            搜索命令
          </button>
          <span
            className={status === "serve ok" ? "status-dot ok" : "status-dot"}
            title={status}
            aria-label={`服务状态：${status}`}
          />
          {/* 一次点击就进体检：三句「这张表哪里有问题」在统计抽屉的顶部，但要穿过菜单才能看到，等于藏起来了。 */}
          {file ? (
            <button
              className="palette-button health-button"
              title="体检：这张表哪里有问题（列数不齐 / 空值 / 重复）"
              onClick={() => setDrawer("stats")}
            >
              体检
            </button>
          ) : null}
          {/* 目录体检：表多的时候，一张一张打开是不现实的。 */}
          <button
            className="palette-button folder-health-button"
            title="目录体检：一次看完这个文件夹里的所有表，按脏的程度排序"
            onClick={() => setFolderHealthOpen(true)}
          >
            目录体检
          </button>
          {switchNotice ? (
            <div
              className="app-switch-overlay"
              role="status"
              aria-live="assertive"
              style={{
                position: "fixed",
                inset: 0,
                zIndex: 9999,
                display: "grid",
                placeItems: "center",
                background: "rgba(0, 0, 0, 0.55)",
                color: "#fff",
                font: "600 20px/1.5 system-ui, sans-serif",
                textAlign: "center",
                padding: 24,
              }}
            >
              {switchNotice}
            </div>
          ) : null}
          {appMode ? (
            <button
              className="palette-button app-switch-button"
              title="换一个文件夹：重新选择，并在新窗口里打开"
              disabled={switchingFolder}
              onClick={() => {
                setSwitchingFolder(true);
                switchAppFolder()
                  .then((result) => {
                    const base = result.base;
                    if (!base) throw new Error("新工作台没有给出地址");
                    setSwitchNotice(result.message ?? `已换到「${result.folder ?? "新文件夹"}」，正在切换窗口…`);
                    // One page: show the notice over the old table, then move this window to
                    // the replacement server. The server retires the old process later.
                    window.setTimeout(() => window.location.assign(base), 1500);
                  })
                  .catch((problem: unknown) => {
                    setSwitchNotice("");
                    window.alert(`换文件夹失败：${problem instanceof Error ? problem.message : String(problem)}`);
                  })
                  .finally(() => setSwitchingFolder(false));
              }}
            >
              {switchingFolder ? "正在选择…" : "换一个文件夹"}
            </button>
          ) : null}
          <SettingsMenu
            openSignal={settingsSignal}
            status={status}
            base={base}
            onBase={setBase}
            dir={dir}
            onDir={setDir}
            files={files}
            file={file}
            onOpen={(next) => openFile(next, dir)}
            compare={compare}
            onCompare={setCompare}
            theme={theme}
            onTheme={pickTheme}
            onReconnect={() => {
              setApiBase(base);
              setStatus("reconnecting…");
              health()
                .then(() => setStatus("serve ok"))
                .catch((problem: unknown) => setStatus(String(problem)));
            }}
          />
        </div>
      </div>

      {/* Row 2: the five quick tools; everything else lives in the menus. */}
      <div className="quick-tools" role="toolbar" aria-label="快速访问">
        {QUICK_TOOLS.filter((tool) => tool.id !== "export").map((tool) => (
          <button
            key={tool.id}
            className="quick-tool"
            title={tool.title}
            onClick={() => runCommand(tool.id)}
          >
            {tool.label}
          </button>
        ))}
        <div className="quick-export">
          <button
            className="quick-tool"
            title="导出 CSV / xlsx / JSON / NDJSON 或预览导出"
            aria-expanded={exportOpen}
            onClick={() => setExportOpen((value) => !value)}
          >
            导出 ▾
          </button>
          {exportOpen ? (
            <div className="quick-export-list" role="menu">
              {EXPORT_ITEMS.map((item) => (
                <button
                  key={item.id}
                  role="menuitem"
                  title={ROW_COUNTED.has(item.id) ? exportCapHint(gridRows) : undefined}
                  onClick={() => {
                    setExportOpen(false);
                    runCommand(item.id);
                  }}
                >
                  {ROW_COUNTED.has(item.id) ? exportHintLabel(item.label, gridRows) : item.label}
                </button>
              ))}
            </div>
          ) : null}
        </div>
      </div>

      {/* Row 3: the formula bar — name box, fx, one editing box. */}
      <WorkTabs
        tabs={tabs}
        active={file}
        marks={tabMarks}
        onActivate={activateWorkTab}
        onClose={(next) => {
          const guard = closeGuard({ name: next.split("/").pop() ?? next, staged: tabMarks[next]?.staged ?? 0 });
          if (guard.ask) {
            setCloseAsk(next);
            return;
          }
          closeWorkTab(next);
        }}
      />

      <div className="formula-bar">
        <input
          className="name-box"
          value={address}
          readOnly
          title="选中的单元格"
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
          title="这张表最近用过的公式"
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
          placeholder={active ? "输入新内容，回车预览（再确认才写入）" : "选中一个单元格"}
          disabled={!active}
        />
        <button onClick={submitFormula} disabled={!active}>
          {formula.trim().startsWith("=") ? "计算并预览" : "预览编辑"}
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
                    pendingFilter && pendingFilter.file === file
                      ? { where: pendingFilter.clause, order: "" }
                      : shared && shared.path === file
                        ? { where: shared.where, order: shared.order }
                        : undefined
                  }
                  onPanel={(panel) => setDrawer(panel as Exclude<Drawer, null>)}
                  onFolderHealth={() => setFolderHealthOpen(true)}
                  onOpenHelp={(query) => {
                    setHelpQuery(query);
                    setHelpOpen(true);
                  }}
                  onActive={reportActive}
                  commitCell={commitCell}
                  commands={commands}
                  onOpenFile={(next) => openFile(next, dir)}
                  onRows={reportRows}
                  onStaged={setStagedEdits}
                  onHelp={(query) => {
                    setHelpQuery(query);
                    setHelpOpen(true);
                  }}
                  onMark={(mark) => {
                    setTabMarks((current) => {
                      const before = current[file];
                      if (before && before.label === mark.label && before.title === mark.title) return current;
                      return { ...current, [file]: mark };
                    });
                  }}
                />
                {compare && compare !== file ? (
                  <div className="compare-strip">
                    <span className="recent-label">{compare}</span>
                    <DataTable path={compare} scope="compare" />
                  </div>
                ) : null}
              </>
            )
          ) : filesLoaded ? (
            <div className="empty-landing">
              {/* The first screen most people meet: the server is not running. The command is copyable here, because the
                  reader is looking at this page and not at a terminal. */}
              {/连不上|refused|network|fetch/i.test(loadingError) ? (
                <div className="serve-command" role="note">
                  <p className="hint">服务还没起来。复制这一行到终端跑，然后回来点「重试」：</p>
                  <div className="serve-command-row">
                    <code>{serveInvocation(apiBase()).command}</code>
                    <button
                      className="button-link"
                      onClick={() => {
                        void navigator.clipboard
                          ?.writeText(serveInvocation(apiBase()).command)
                          .then(() => setCopyState("copied"))
                          .catch(() => setCopyState("failed"));
                      }}
                    >
                      {copyState === "copied" ? "已复制" : copyState === "failed" ? "复制失败，请手动选中" : "复制命令"}
                    </button>
                    <button
                      className="button-link"
                      onClick={() => {
                        setFilesLoaded(false);
                        setLoadingError("");
                        setDir((value) => value);
                      }}
                    >
                      重试
                    </button>
                  </div>
                  {serveInvocation(apiBase()).notes.map((note) => (
                    <p className="hint" key={note}>
                      {note}
                    </p>
                  ))}
                  <p className="hint">{serveStartedHint(apiBase())}</p>
                </div>
              ) : null}
              {/连不上|refused|network|fetch/i.test(loadingError) ? null : (
              <p className="hint">{landingPlan({ loadError: loadingError, fileCount: files.length, landing, hasRecent: recent.length > 0 }).text}</p>
              )}
              {(() => {
                // The connection block above already says what to do; a second button would be a second decision.
                if (/连不上|refused|network|fetch/i.test(loadingError)) return null;
                const plan = landingPlan({ loadError: loadingError, fileCount: files.length, landing, hasRecent: recent.length > 0 });
                if (plan.action === "none") return null;
                return (
                  <button
                    className="button-link"
                    onClick={() => {
                      if (plan.action === "choose-folder") {
                        // The directory field lives in the settings panel; open it for them.
                        setSettingsSignal((value) => value + 1);
                        return;
                      }
                      if (plan.action === "create-sample") {
                        // The server writes the same sheet `csvx demo` produces; the list then has one entry to open.
                        void createSample()
                          .then(() => listFiles(dir))
                          .then((result: { files: { path: string }[] }) => {
                            const paths = result.files.map((entry: { path: string }) => entry.path);
                            setFiles(paths);
                            if (paths.length > 0) openFile(paths[0], dir);
                          })
                          .catch((problem: unknown) => setLoadingError(String(problem)));
                        return;
                      }
                      openFile(pickStartFile(files, recent, dir) ?? files[0], dir);
                    }}
                  >
                    {plan.label}
                  </button>
                );
              })()}
              {/* 示例是入口，不是牢笼：数据在别的文件夹的人要能直接换过去，而不是先看示例再找 ⚙。 */}
              {landingPlan({ loadError: loadingError, fileCount: files.length, landing, hasRecent: recent.length > 0 }).action ===
              "create-sample" ? (
                <button
                  className="button-link"
                  onClick={() => setSettingsSignal((value) => value + 1)}
                >
                  换成我的文件夹…
                </button>
              ) : null}
            </div>
          ) : (
            <div className="skeleton-grid" aria-label="正在加载表格">
              <div className="skeleton-header" />
              {Array.from({ length: 14 }, (_, index) => (
                <div key={index} className="skeleton-row" />
              ))}
            </div>
          )}
        </section>
        {showsScrim(drawerOverlays(viewportWidth), drawer !== null) ? (
          // The floating drawer covers the table; dimming it makes "click outside" obvious.
          <div className="drawer-scrim" onClick={() => setDrawer(null)} aria-hidden="true" />
        ) : null}
        {drawer ? (
          <aside
            className="side-drawer"
            style={{ width: drawerWidth }}
            onScroll={(event) => {
              const node = event.currentTarget;
              // The drawer scrolls on its own; the cue keeps the rest from looking missing.
              setDrawerCue(verticalCue(node.scrollTop, node.clientHeight, node.scrollHeight));
            }}
          >
            <span
              className="drawer-resize"
              title="拖动改宽度，双击恢复默认"
              onMouseDown={(event) => {
                event.preventDefault();
                drawerDrag.current = { startX: event.clientX, startWidth: drawerWidth };
                const move = (moveEvent: MouseEvent) => {
                  const drag = drawerDrag.current;
                  if (!drag) return;
                  setDrawerWidth(resizeFromDrag(drag.startWidth, moveEvent.clientX - drag.startX));
                };
                const up = () => {
                  drawerDrag.current = null;
                  document.removeEventListener("mousemove", move);
                  document.removeEventListener("mouseup", up);
                  setDrawerWidth((current) => {
                    saveDrawerWidth(current);
                    return current;
                  });
                };
                document.addEventListener("mousemove", move);
                document.addEventListener("mouseup", up);
              }}
              onDoubleClick={() => setDrawerWidth(resetDrawerWidth())}
            />
            <header className="section-head">
              <h2>{PANELS.find((panel) => panel.id === drawer)?.label ?? "面板"}</h2>
              <button className="link-button" onClick={() => setDrawer(null)}>
                关闭
              </button>
            </header>
            {drawer === "stats" && file ? (
              <StatsPanel path={file} onAction={(id, value) => commands.current?.[id]?.(value)} />
            ) : null}
            {drawer === "insights" && file ? <InsightsPanel path={file} /> : null}
            {drawer === "preview" && file ? (
              <SheetPreviewPanel path={file} sheets={sheets} onOpen={(name) => openFile(sheetPathInRoot(name, bookRoot), dir)} />
            ) : null}
            {drawer === "report" && file ? <ReportPanel path={file} /> : null}
            {drawer === "validate" && file ? <ValidatePanel path={file} /> : null}
            {drawer === "xlsx" && file ? <XlsxPanel path={file} onPathChange={(next) => openFile(next, dir)} /> : null}
            {drawer === "catalog" ? (
              <>
                <CatalogPanel />
                <BookPanel onOpen={(name) => openFile(sheetPathInRoot(name, bookRoot), dir)} />
              </>
            ) : null}
            {/* Says how much of this panel is still below the fold. */}
            <div className={drawerCue.below ? "drawer-cue" : "drawer-cue hidden"} aria-hidden={!drawerCue.below}>
              {drawerCue.below ? drawerCue.hint : ""}
            </div>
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
            onClick={() => openFile(sheetPathInRoot(sheet.path, bookRoot), dir)}
            title={`${sheet.rows ?? "?"} 行 · ${sheet.columns ?? "?"} 列`}
          >
            {sheet.name}
          </button>
        ))}
        {sheets.length === 0 ? <span className="hint">这个目录里没有表格</span> : null}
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
          onOpenFile={(next, clause) => {
            setLookupOpen(false);
            // 「只看没匹配的 N 行」：子句要等新表真的成了当前表再套上——当场调用会被紧接着的读表覆盖
            // （实测：点了按钮、表也开了，但仍是 28 行全表，筛选没生效）。
            if (clause) setPendingFilter({ file: next, clause });
            openFile(next, dir);
          }}
        />
      ) : null}
      {closeAsk ? (
        (() => {
          const guard = closeGuard({
            name: closeAsk.split("/").pop() ?? closeAsk,
            staged: tabMarks[closeAsk]?.staged ?? 0,
          });
          return (
            <div className="dialog-backdrop" onClick={() => setCloseAsk(null)}>
              <section className="dialog danger-dialog" onClick={(event) => event.stopPropagation()}>
                <DialogKeys onClose={() => setCloseAsk(null)} />
                <h2>关掉这个标签？</h2>
                <p className="hint">{guard.question}</p>
                <p className="hint">{guard.keeps}</p>
                <div className="dialog-actions">
                  <button
                    className="danger"
                    onClick={() => {
                      const target = closeAsk;
                      setCloseAsk(null);
                      if (target) closeWorkTab(target);
                    }}
                  >
                    {guard.confirm}
                  </button>
                  <button className="link-button" onClick={() => setCloseAsk(null)}>
                    取消
                  </button>
                </div>
              </section>
            </div>
          );
        })()
      ) : null}
      {footprintOpen ? (
        <FootprintDialog
          dir={dir}
          onClose={() => setFootprintOpen(false)}
          onOpenSheet={(next) => {
            setFootprintOpen(false);
            openFile(next, dir);
          }}
        />
      ) : null}
      {historyOpen && file ? (
        <HistoryDialog
          path={file}
          onClose={() => setHistoryOpen(false)}
          onChanged={() => {
            // 退回之后表要重读，但**别关掉对话框**：结果句就写在里面，关了等于把结果藏起来
            // （12-14 实测：退回成功、对话框却自己消失，用户看不到「已退回 5 步」）。
            openFile(file, dir);
          }}
        />
      ) : null}
      {folderHealthOpen ? (
        <FolderHealthDialog
          dir={dir}
          onClose={() => setFolderHealthOpen(false)}
          onOpenSheet={(next) => {
            setFolderHealthOpen(false);
            openFile(next, dir);
          }}
        />
      ) : null}
      {helpOpen ? (
        <HelpOverlay
          initialQuery={helpQuery}
          onClose={() => {
            setHelpOpen(false);
            setHelpQuery("");
          }}
        />
      ) : null}
      {paletteOpen ? (
        <CommandPalette
          files={files}
          onRun={runCommand}
          onClose={() => setPaletteOpen(false)}
        />
      ) : null}
    </main>
  );
}
