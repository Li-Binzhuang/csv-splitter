import { DialogKeys } from "./DialogKeys";
import { useEffect, useRef, useState } from "react";
import { favCountLabel, favEmptyHint, favLabel, type FilterFavourite } from "../lib/filterfav";
import { parseFavsJson, serializeFavs } from "../lib/favport";
import { importConflictNames, importConflictSummary, importPreviewNames, importPreviewSummary } from "../lib/favimportpreview";
import { favExportFilename } from "../lib/favfilename";
import { favExportNotice } from "../lib/favexportnotice";
import { importSourceLabel } from "../lib/favimportname";
import { importStats, importStatsLabel } from "../lib/favimportstats";
import { fileTypeError, fileTypeHint, isJsonFile } from "../lib/favfiletype";
import { clearImportDraft } from "../lib/importcancel";
import { emptyFileHint, isEmptyImport } from "../lib/favemptyfile";
import { closePrompt, needsCloseConfirm } from "../lib/favcloseconfirm";
import { escapeAction, escapeHint } from "../lib/favescape";
import { searchFavs, searchSummary } from "../lib/favsearch";
import { isSearchShortcut, searchShortcutHint } from "../lib/favshortcut";
import { clauseSortLabel, clauseSortSummary, sortButtonLabel, sortFavs, sortFavsByClauses, sortSummary, type FavOrder } from "../lib/favsort";
import { initialFocusField } from "../lib/favautofocus";
import { FAV_NOTICE_MS } from "../lib/favnotetimeout";
import { clipboardErrorHint } from "../lib/favclipboarderror";
import { shouldAutoClear } from "../lib/favnoticestate";
import { favNoticeClass } from "../lib/favnoticeseverity";
import { dismissLabel } from "../lib/favdismiss";
import { errorIcon, successIcon } from "../lib/favnoticeicon";
import { clearSearchLabel, noResultClearLabel } from "../lib/favsearchclear";
import { noResultMessage } from "../lib/favnoresult";
import { highlightName, highlightTotal, highlightTotalLabel } from "../lib/favhighlight";
import { emptySortSummary } from "../lib/favemptysort";
import { emptySortTitle } from "../lib/favemptytitle";
import { clauseCountLabel } from "../lib/favclauselabel";
import { favModeBadge } from "../lib/favmodebadge";
import { sourceSheetLabel } from "../lib/favsourcename";
import { clausePreview } from "../lib/favclausehint";
import { copyName } from "../lib/favcopy";
import { favClipboardNotice, favClipboardText, favClipboardTitle } from "../lib/favclipboard";
import { sheetNameFromPath } from "../lib/favsourcename";
import { disabledExportCount, exportTitle } from "../lib/favexportdisable";
import { favDeleteCount, favDeletePrompt } from "../lib/favdelete";
import { favOverwriteCount, favOverwritePrompt } from "../lib/favoverwrite";

interface Props {
  path: string;
  clauses: string[];
  mode: "all" | "any";
  favourites: FilterFavourite[];
  onCreate: (name: string, clauses: string[], mode: "all" | "any") => void;
  onImport: (favs: FilterFavourite[]) => void;
  onRename: (from: string, to: string) => void;
  onApply: (fav: FilterFavourite) => void;
  onDelete: (name: string) => void;
  onClose: () => void;
}

// Save the current filter set under a name and reapply it later. Ordering and
// the journal are untouched; only the filter clauses and all/any mode change.
export function FilterFavouritesDialog({
  path,
  clauses,
  mode,
  favourites,
  onCreate,
  onImport,
  onRename,
  onApply,
  onDelete,
  onClose,
}: Props) {
  const [name, setName] = useState("");
  const [pendingDelete, setPendingDelete] = useState("");
  const [pendingOverwrite, setPendingOverwrite] = useState("");
  const [renaming, setRenaming] = useState("");
  const [renameDraft, setRenameDraft] = useState("");
  const [pendingImport, setPendingImport] = useState<FilterFavourite[]>([]);
  const [exportNote, setExportNote] = useState("");
  const [importFileName, setImportFileName] = useState("");
  const [importFileError, setImportFileError] = useState(false);
  const [importEmpty, setImportEmpty] = useState(false);
  const [pendingClose, setPendingClose] = useState(false);
  const [search, setSearch] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);
  const nameRef = useRef<HTMLInputElement>(null);
  const [sortOrder, setSortOrder] = useState<FavOrder>("az");
  const [sorted, setSorted] = useState(false);
  const [byClauses, setByClauses] = useState(false);
  const [copyNote, setCopyNote] = useState("");
  const [copyError, setCopyError] = useState("");

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (isSearchShortcut(event.key, event.ctrlKey, event.metaKey)) {
        event.preventDefault();
        searchRef.current?.focus();
        return;
      }
      if (event.key !== "Escape") return;
      if (escapeAction(pendingImport.length) === "confirm") {
        setPendingClose(true);
      } else {
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pendingImport.length, onClose]);

  useEffect(() => {
    if (initialFocusField() === "name") nameRef.current?.focus();
  }, []);

  useEffect(() => {
    if (copyNote === "" || !shouldAutoClear(false)) return;
    const timer = window.setTimeout(() => setCopyNote(""), FAV_NOTICE_MS);
    return () => window.clearTimeout(timer);
  }, [copyNote]);

  const filtered = searchFavs(favourites, search);
  const shown = byClauses
    ? sortFavsByClauses(filtered)
    : sorted
      ? sortFavs(filtered, sortOrder)
      : filtered;

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog fav-dialog" role="dialog" aria-modal="true" aria-labelledby="filter-favourites-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="filter-favourites-dialog-title">筛选收藏夹 <span className="hint">{favCountLabel(favourites.length)}</span></h2>
        <p className="hint">{sourceSheetLabel(path)}</p>
        <p className="hint">
          当前 {clauses.length} 条筛选（{mode === "any" ? "任一" : "全部"}）；收藏后只替换筛选，不影响排序与数据。
        </p>
        <div className="dialog-grid">
          <input
            ref={searchRef}
            value={search}
            placeholder="按名称筛选收藏…"
            onChange={(event) => setSearch(event.target.value)}
          />
        </div>
        {search.trim() !== "" ? (
          <p className="hint">
            {searchSummary(shown.length, favourites.length, search)}
            {highlightTotalLabel(highlightTotal(shown, search), search) ? `，${highlightTotalLabel(highlightTotal(shown, search), search)}` : ""}
            <button
              className="button-link"
              onClick={() => {
                setSearch("");
                searchRef.current?.focus();
              }}
            >
              {clearSearchLabel()}
            </button>
          </p>
        ) : null}
        <div className="clean-actions">
          <button
            className="button-link"
            onClick={() => {
              setByClauses(false);
              setSorted(true);
              setSortOrder(sortOrder === "az" ? "za" : "az");
            }}
          >
            {sortButtonLabel(sortOrder)}
          </button>
          <button
            className="button-link"
            onClick={() => {
              setSorted(false);
              setByClauses(true);
            }}
          >
            {clauseSortLabel()}
          </button>
          {byClauses ? <span className="hint">{clauseSortSummary()}</span> : sorted ? <span className="hint">{sortSummary(sortOrder)}</span> : null}
        </div>
        <div className="dialog-grid">
          <input
            ref={nameRef}
            value={name}
            placeholder="收藏名，如：CDMX 大单" onChange={(event) => setName(event.target.value)} />
          <button
            className="primary"
            disabled={!name.trim() || clauses.length === 0}
            onClick={() => {
              const clean = name.trim();
              if (favourites.some((fav) => fav.name === clean) && pendingOverwrite !== clean) {
                setPendingOverwrite(clean);
                return;
              }
              onCreate(clean, clauses, mode);
              setPendingOverwrite("");
              setName("");
            }}
          >
            收藏当前筛选
          </button>
        </div>
        {pendingOverwrite ? (
          <div className="hint">
            {favOverwritePrompt(pendingOverwrite)}确认项 {favOverwriteCount()}。
            <button className="button-link" onClick={() => setPendingOverwrite("")}>取消</button>
          </div>
        ) : null}
        {favourites.length === 0 ? (
          <p className="hint">{favEmptyHint()}</p>
        ) : shown.length === 0 ? (
          <div className="hint">
            <p>
              {noResultMessage(search, favourites.length)}
              <button
                className="button-link"
                onClick={() => {
                  setSearch("");
                  searchRef.current?.focus();
                }}
              >
                {noResultClearLabel()}
              </button>
            </p>
            {emptySortSummary(sorted ? sortOrder : null, byClauses) ? (
              <p>
                <strong>{emptySortTitle()}：</strong>
                {emptySortSummary(sorted ? sortOrder : null, byClauses)}
              </p>
            ) : null}
          </div>
        ) : (
          <div className="groups-list">
            {shown.map((fav) => (
              <div className="group-item" key={fav.name} title={clausePreview(fav)}>
                <strong>
                  {highlightName(fav.name, search).map((part, index) =>
                    part.hit ? <mark key={index}>{part.text}</mark> : <span key={index}>{part.text}</span>,
                  )}
                </strong>
                <span className="hint">{favLabel(fav)}</span>
                <span className="hint">{clauseCountLabel(fav)}</span>
                <span className="chip static">{favModeBadge(fav)}</span>
                {renaming === fav.name ? (
                  <>
                    <input
                      value={renameDraft}
                      size={14}
                      onChange={(event) => setRenameDraft(event.target.value)}
                    />
                    <button
                      className="button-link"
                      onClick={() => {
                        onRename(fav.name, renameDraft);
                        setRenaming("");
                      }}
                    >
                      保存改名
                    </button>
                    <button className="button-link" onClick={() => setRenaming("")}>取消</button>
                  </>
                ) : (
                  <button
                    className="button-link"
                    onClick={() => {
                      setRenaming(fav.name);
                      setRenameDraft(fav.name);
                    }}
                  >
                    改名
                  </button>
                )}
                <button
                  className="button-link"
                  onClick={() => onCreate(copyName(fav.name, favourites.map((entry) => entry.name)), fav.clauses, fav.mode)}
                >
                  复制
                </button>
                <button
                  className="button-link"
                  title={favClipboardTitle(fav)}
                  onClick={() => {
                    setCopyError("");
                    setCopyNote("");
                    void navigator.clipboard
                      .writeText(favClipboardText(fav))
                      .then(() => setCopyNote(favClipboardNotice(fav, sheetNameFromPath(path))))
                      .catch(() => {
                        setCopyNote("");
                        setCopyError(clipboardErrorHint());
                      });
                  }}
                >
                  复制条件
                </button>
                <button className="button-link" onClick={() => onApply(fav)}>
                  套用
                </button>
                {pendingDelete === fav.name ? (
                  <>
                    <span className="hint">{favDeletePrompt(fav.name)}确认项 {favDeleteCount()}。</span>
                    <button
                      className="button-link"
                      onClick={() => {
                        onDelete(fav.name);
                        setPendingDelete("");
                      }}
                    >
                      确认删除
                    </button>
                    <button className="button-link" onClick={() => setPendingDelete("")}>取消</button>
                  </>
                ) : (
                  <button className="button-link" onClick={() => setPendingDelete(fav.name)}>
                    删除
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
        {pendingImport.length > 0 ? (
          <div className="hint">
            <p>{importPreviewSummary(pendingImport)}；确认后才会写入。</p>
            <p className="hint">{importSourceLabel(importFileName)}</p>
            <p className="hint">
              {importStatsLabel(importStats(pendingImport, favourites.map((fav) => fav.name)))}
            </p>
            <p className="hint">{importConflictSummary(importConflictNames(pendingImport, favourites.map((fav) => fav.name)))}</p>
            <ul className="reset-view-list">
              {importPreviewNames(pendingImport).map((name) => (
                <li key={name}>
                  {name}
                  {favourites.some((fav) => fav.name === name) ? "（重名，将跳过）" : ""}
                </li>
              ))}
            </ul>
            <button
              className="primary"
              onClick={() => {
                onImport(pendingImport);
                setPendingImport([]);
              }}
            >
              确认导入 {pendingImport.length} 条
            </button>
            <button
              className="button-link"
              onClick={() => {
                const cleared = clearImportDraft();
                setPendingImport(cleared.pending as FilterFavourite[]);
                setImportFileName(cleared.fileName);
                setImportFileError(cleared.error);
                setImportEmpty(false);
              }}
            >
              取消
            </button>
          </div>
        ) : null}
        {copyNote ? <p className={favNoticeClass(false)}>{successIcon()} {copyNote}</p> : null}
        {copyError ? (
          <p className={favNoticeClass(true)}>
            {errorIcon()} {copyError}
            <button className="button-link" onClick={() => setCopyError("")}>{dismissLabel()}</button>
          </p>
        ) : null}
        {exportNote ? <p className="hint">{exportNote}</p> : null}
        {importFileName ? (
          <p className={importFileError ? "error" : "hint"}>{fileTypeHint(importFileName)}</p>
        ) : null}
        {importEmpty ? <p className="hint">{emptyFileHint()}</p> : null}
        {pendingClose ? (
          <p className="hint">{closePrompt(pendingImport.length)}</p>
        ) : null}
        <p className="hint">{escapeHint()}</p>
        <p className="hint">{searchShortcutHint()}</p>
        <div className="clean-actions">
          <button
            disabled={disabledExportCount(favourites.length) > 0}
            title={exportTitle(favourites.length, favExportFilename(path))}
            onClick={() => {
              const blob = new Blob([serializeFavs(favourites)], { type: "application/json" });
              const url = URL.createObjectURL(blob);
              const anchor = document.createElement("a");
              anchor.href = url;
              const filename = favExportFilename(path);
              anchor.download = filename;
              anchor.click();
              URL.revokeObjectURL(url);
              setExportNote(favExportNotice(favourites.length, filename));
            }}
          >
            导出收藏
          </button>
          <label className="button-link">
            导入收藏
            <input
              type="file"
              accept="application/json,.json"
              hidden
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (!file) return;
                setImportFileName(file.name);
                setImportFileError(fileTypeError(file.name));
                setImportEmpty(false);
                if (!isJsonFile(file.name)) {
                  setPendingImport([]);
                  return;
                }
                void file.text().then((raw) => {
                  const parsed = parseFavsJson(raw, path);
                  setPendingImport(parsed);
                  setImportEmpty(isEmptyImport(parsed.length));
                });
                event.target.value = "";
              }}
            />
          </label>
          {pendingClose ? (
            <>
              <button
                className="primary"
                onClick={() => {
                  setPendingClose(false);
                  onClose();
                }}
              >
                确认关闭
              </button>
              <button className="button-link" onClick={() => setPendingClose(false)}>返回</button>
            </>
          ) : (
            <button
              onClick={() => {
                if (needsCloseConfirm(pendingImport.length)) {
                  setPendingClose(true);
                } else {
                  onClose();
                }
              }}
            >
              关闭
            </button>
          )}
        </div>
      </section>
    </div>
  );
}
