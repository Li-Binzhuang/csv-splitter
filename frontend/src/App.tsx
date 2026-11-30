import { useEffect, useState } from "react";
import { DataTable } from "./components/DataTable";
import { InsightsPanel } from "./components/InsightsPanel";
import { XlsxPanel } from "./components/XlsxPanel";
import { ReportPanel } from "./components/ReportPanel";
import { StatsPanel } from "./components/StatsPanel";
import { ValidatePanel } from "./components/ValidatePanel";
import { BookPanel } from "./components/BookPanel";
import { CatalogPanel } from "./components/CatalogPanel";
import { HelpOverlay } from "./components/HelpOverlay";
import { isCloseKey, isHelpKey } from "./lib/shortcuts";
import { apiBase, health, listFiles, setApiBase } from "./lib/api";
import { loadRecent, pushRecent, saveRecent, type RecentEntry } from "./lib/recent";
import {
  applyTheme,
  loadTheme,
  resolveTheme,
  saveTheme,
  type ThemePreference,
} from "./lib/theme";

export function App() {
  const [base, setBase] = useState(apiBase());
  const [status, setStatus] = useState("checking csvx serve…");
  const [files, setFiles] = useState<string[]>([]);
  const [file, setFile] = useState<string>("");
  const [dir, setDir] = useState(".");
  const [recent, setRecent] = useState<RecentEntry[]>([]);
  const [theme, setTheme] = useState<ThemePreference>("system");
  const [compare, setCompare] = useState("");
  const [helpOpen, setHelpOpen] = useState(false);

  useEffect(() => {
    const preference = loadTheme();
    setTheme(preference);
    const query = globalThis.matchMedia?.("(prefers-color-scheme: dark)");
    const apply = () =>
      applyTheme(resolveTheme(preference, query?.matches ?? false));
    apply();
    query?.addEventListener?.("change", apply);
    return () => query?.removeEventListener?.("change", apply);
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // Ignore "?" while typing into an input or the inline cell editor.
      const target = event.target as HTMLElement | null;
      const typing =
        target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement ||
        target?.isContentEditable;
      if (isHelpKey(event.key) && !typing) {
        event.preventDefault();
        setHelpOpen(true);
      }
      if (isCloseKey(event.key) && helpOpen) {
        setHelpOpen(false);
      }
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

  const openFile = (path: string, fromDir: string) => {
    setDir(fromDir);
    setFile(path);
    const next = pushRecent(recent, { path, dir: fromDir });
    setRecent(next);
    saveRecent(next);
  };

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
    listFiles(dir)
      .then((result) => setFiles(result.files.map((entry) => entry.path)))
      .catch(() => setFiles([]));
  }, [dir]);

  return (
    <main className="app">
      <h1>csvx workbench</h1>
      <p className="subtitle">
        Separate frontend. Every row, edit and undo below is the Rust backend's answer —
        this page computes nothing.
      </p>

      <section className="connection">
        <label>
          serve base
          <input
            value={base}
            onChange={(event) => setBase(event.target.value)}
            onBlur={() => {
              setApiBase(base);
              setStatus("reconnecting…");
              health()
                .then(() => setStatus("serve ok"))
                .catch((problem: unknown) => setStatus(String(problem)));
            }}
            size={34}
          />
        </label>
        <span className={status === "serve ok" ? "status ok" : "status"}>{status}</span>
        <label>
          theme
          <select
            value={theme}
            onChange={(event) => pickTheme(event.target.value as ThemePreference)}
          >
            <option value="system">system</option>
            <option value="light">light</option>
            <option value="dark">dark</option>
          </select>
        </label>
      </section>

      <section className="picker">
        <label>
          folder
          <input value={dir} onChange={(event) => setDir(event.target.value)} size={20} />
        </label>
        <label>
          file
          <select
            value={file}
            onChange={(event) => openFile(event.target.value, dir)}
          >
            <option value="">— pick a file —</option>
            {files.map((entry) => (
              <option key={entry} value={entry}>
                {entry}
              </option>
            ))}
          </select>
        </label>
        {files.length === 0 ? <span className="hint">no csv/tsv in this folder</span> : null}
        <label>
          compare
          <select value={compare} onChange={(event) => setCompare(event.target.value)}>
            <option value="">— none —</option>
            {files.map((candidate) => (
              <option key={candidate} value={candidate}>
                {candidate}
              </option>
            ))}
          </select>
        </label>
        {recent.length > 0 ? (
          <div className="recent">
            <span className="recent-label">recent:</span>
            {recent.map((entry) => (
              <button
                key={entry.path}
                className="chip"
                title={`${entry.dir}/${entry.path}`}
                onClick={() => openFile(entry.path, entry.dir)}
              >
                {entry.path}
              </button>
            ))}
          </div>
        ) : null}
      </section>

      <BookPanel onOpen={(name) => openFile(name, dir)} />
      <CatalogPanel />

      {file ? (
        file.toLowerCase().endsWith(".xlsx") ? (
          <XlsxPanel path={file} />
        ) : (
          <>
            <DataTable path={file} />
            <ReportPanel path={file} />
            <InsightsPanel path={file} />
            <StatsPanel path={file} />
            <ValidatePanel path={file} />
            {compare && compare !== file ? (
              <div className="pane compare">
                <h2>{compare}</h2>
                <DataTable path={compare} />
              </div>
            ) : null}
          </>
        )
      ) : (
        <p className="hint">Pick a file above to load /schema + /rows.</p>
      )}
      {helpOpen ? <HelpOverlay onClose={() => setHelpOpen(false)} /> : null}
    </main>
  );
}
