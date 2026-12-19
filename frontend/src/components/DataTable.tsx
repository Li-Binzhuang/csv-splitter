import { DialogKeys } from "./DialogKeys";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  cell,
  job as fetchJob,
  startParquet,
  applyTransaction,
  exportPreview,
  fileUrl,
  filter,
  groupBy,
  journal as fetchJournal,
  previewEdit,
  redo,
  rows as fetchRows,
  schema as fetchSchema,
  search as fetchSearch,
  listFiles,
  analyze as fetchAnalyze,
  sheet as fetchSheet,
  setCellOps,
  UNWRITABLE_VALUE,
  setCellWithExpect,
  undo,
  renameColumn,
  dropColumn,
  type CellResponse,
  type EditPreview,
  type JournalResponse,
  type SchemaResponse,
  sheet,
} from "../lib/api";
import { encodingBadge, misdecodedHint } from "../lib/sourceencoding";
import { emptySheetState } from "../lib/emptysheet";
import { busyMessage, loadingMessage } from "../lib/loadprogress";
import { lastRowIndex, rowCountChip } from "../lib/statusbar";
import { cellMenuItems, menuIdFor } from "../lib/cellmenu";
import { dangerPrompt } from "../lib/danger";
import { UndoSubject, undoAvailable, undoNotice, undoOffer } from "../lib/undoaction";
import { noticeLife } from "../lib/noticetime";
import { Receipt, writeReceipt } from "../lib/receipt";
import { canReplay, replayDetail, replayLabel, sameView } from "../lib/replay";
import { DELIMITER_OPTIONS, delimiterLabel, loadDelimiter, saveDelimiter } from "../lib/delimiter";
import {
  BLOCK_SIZE,
  WindowCache,
  blocksFor,
  visibleRange,
} from "../lib/virtual";
import {
  compressedRange,
  isCompressed,
  compressionNote,
  rowFromScrollTop,
  scrollStep,
  scrollTopForRow,
} from "../lib/scrollmap";
import {
  filenameFromDisposition,
  formatBytes,
  rangeHeader,
  resumeFailureText,
  resumeOffset,
  verifyZip,
  zipStatusText,
} from "../lib/zipdownload";
import { buildClause, joinClauses, operatorsFor } from "../lib/filters";
import { drillClause, drillMessage } from "../lib/chartdrill";
import { suggestValues } from "../lib/suggest";
import { cellCount, cellsInRange, rangeOps } from "../lib/ranges";
import { moveFor, nextCell, tabExitsGrid } from "../lib/keys";
import { activeCellId, cellDomId, focusIndicator } from "../lib/gridfocus";
import { frozenLayout, pinLabel, togglePin } from "../lib/frozen";
import {
  FROZEN_ROWS_V1,
  FROZEN_STORE_V1,
  freezePrefix,
  frozenFor,
  frozenRowsFor,
  parseFrozenRows,
  parseFrozenStore,
  setFrozenFor,
  setFrozenRowsFor,
} from "../lib/frozenstore";
import { FreezeDialog } from "./FreezeDialog";
import { WorkspaceDialog } from "./WorkspaceDialog";
import { CommentsDialog } from "./CommentsDialog";
import { DataDictionaryDialog } from "./DataDictionaryDialog";
import { DateRangeDialog } from "./DateRangeDialog";
import { CellRulesDialog } from "./CellRulesDialog";
import { ImportDialog } from "./ImportDialog";
import { MultiSummaryDialog } from "./MultiSummaryDialog";
import { ExportBundleDialog } from "./ExportBundleDialog";
import { LinkColumnDialog } from "./LinkColumnDialog";
import { HistogramDialog } from "./HistogramDialog";
import { TimelineDialog } from "./TimelineDialog";
import { QualityDialog } from "./QualityDialog";
import { OutlierDialog } from "./OutlierDialog";
import { ColumnGroupsDialog } from "./ColumnGroupsDialog";
import { FilterFavouritesDialog } from "./FilterFavouritesDialog";
import { SizeTemplatesDialog } from "./SizeTemplatesDialog";
import { ColumnNotesDialog } from "./ColumnNotesDialog";
import { COL_NOTES_V1, columnNotesFor, parseColumnNotes, type ColumnNoteStore } from "../lib/colnotes";
import { SIZE_TEMPLATES_V1, parseSizeTemplates, removeSizeTemplate, saveSizeTemplate, sizeTemplatesFor, type SizeTemplateMap } from "../lib/sizetemplate";
import { FILTER_FAV_V1, filterFavsFor, parseFilterFavs, removeFilterFav, renameFilterFav, renameFavNotice, saveFilterFav, type FilterFavMap } from "../lib/filterfav";
import { importNotice, mergeFavs } from "../lib/favport";
import { restoreFocusTarget } from "../lib/favfocusrestore";
import { favApplyNotice } from "../lib/favapply";
import { COL_GROUPS_V1, groupHidden, groupsFor, parseGroups, removeGroup, saveGroup, type ColumnGroupMap } from "../lib/colgroups";
import { isOutlier, type OutlierBounds } from "../lib/outliers";
import { numericSeries, sparklineLabel, sparklinePoints } from "../lib/sparkline";
import { markdownSummary, markdownTable } from "../lib/markdown";
import { CELL_RULES_V1, warningsFor, type CellRuleStore } from "../lib/cellrules";
import { clearHighlightMessage, highlightMessage, rowMatches, type HighlightPick } from "../lib/chartlink";
import { WORKSPACE_STORE_V1, parseWorkspaces, saveWorkspace, removeWorkspace, snapshotsFor, type WorkspaceMap } from "../lib/workspace";
import { columnWidths, leftOffsets } from "../lib/widths";
import { rowNumberWidth } from "../lib/rownumber";
import { commitHint } from "../lib/resizecommit";
import { heightCommitHint } from "../lib/heightcommit";
import { heightResetNotice } from "../lib/heightreset";
import { grew, widen, windowWidths, type WidthMemory } from "../lib/autofit";
import { summaryLine } from "../lib/summary";
import { resolveTotal } from "../lib/total";
import { MAX_REPLACE_ROWS, replaceOps } from "../lib/replace";
import { selectionTsv } from "../lib/tsv";
import { nextSort, orderFor, sortArrow, sortFromOrder, sortOrderFor, type SortState } from "../lib/sort";
import { clauseForValue, countShare, topValues, type TopValue } from "../lib/top";
import { parseJump } from "../lib/goto";
import { pushJump, type JumpEntry } from "../lib/jumpnav";
import { hitIndexes, isHit } from "../lib/hits";
import { hitLabel, hitPosition, nextHit, prevHit } from "../lib/searchnav";
import { journalSummary, lastOperation, operationLines } from "../lib/journal";
import { describeCell, displayValue } from "../lib/cell";
import { GoToDialog } from "./GoToDialog";
import { ColumnQuickMenu } from "./ColumnQuickMenu";
import { ConditionalFormatDialog } from "./ConditionalFormatDialog";
import { RuleManagerDialog } from "./RuleManagerDialog";
import { NameManagerDialog } from "./NameManagerDialog";
import { StylePresetDialog } from "./StylePresetDialog";
import { PageSetupDialog } from "./PageSetupDialog";
import { FreezePaneDialog } from "./FreezePaneDialog";
import { RangeFilterDialog } from "./RangeFilterDialog";
import {
  loadRowStore,
  paneSummary,
  rowsFor,
  saveRowStore,
  withRows,
  type FreezePanePlan,
} from "../lib/frozenpane";
import { addReply, loadReplies, removeReply, repliesFor, saveReplies, type ReplyStore } from "../lib/replies";
import {
  endsColPage,
  endsRowPage,
  loadPageSetupStore,
  normalizeSetup,
  pageSummary,
  savePageSetupStore,
  setupFor,
  withSetup,
} from "../lib/pagination";
import { gridClassName, loadPresetStore, presetFor, presetLabel, savePresetStore, withPreset } from "../lib/stylepreset";
import { loadNameStore, saveNameStore, type NameStore } from "../lib/names";
import { loadRuleStore, rulesFor, saveRuleStore, withRules } from "../lib/rulemanager";
import { colorFor, type FormatRule } from "../lib/conditional";
import { NumberFormatDialog } from "./NumberFormatDialog";
import { ConvertDialog } from "./ConvertDialog";
import { PrintDialog } from "./PrintDialog";
import { defaultPrintConfig, normalizePrintConfig, parsePrintStore, printChrome, printPageRule, PRINT_STORE_V1, type PrintConfig } from "../lib/printview";
import { ExportColumnsDialog } from "./ExportColumnsDialog";
import { PasteDialog } from "./PasteDialog";
import { ReplaceDialog } from "./ReplaceDialog";
import { CleanDialog } from "./CleanDialog";
import { CommentDialog } from "./CommentDialog";
import { getComment, loadComments, saveComments, setComment, type CommentStore } from "../lib/comments";
import { cellAddress } from "../lib/grid";
import { deleteRowOp, insertAboveOp, insertBelowOp, rowOpsLabel } from "../lib/rowops";
import {
  clearStoredHeight,
  dragRowHeight,
  loadHeights,
  saveHeights,
  setStoredHeight,
} from "../lib/rowheight";
import { barPercent, scalesFrom } from "../lib/databar";
import { isColumnBarHidden, loadBarHidden, saveBarHidden, toggleColumnBar } from "../lib/barbatch";
import { shareHash, shareUrl } from "../lib/shareview";
import { lineFor, statLine } from "../lib/statline";
import { findAllList, findAllSummary, findRowLabel } from "../lib/findall";
import { resolveShortcut } from "../lib/shortcuts";
import { exportCaption, filteredExportUrl, hasFilter, zipExportName, zipExportUrl, zipFailureText, exportDownloadName, normaliseDownloadName, type ExportScope } from "../lib/filteredexport";
import { exportEdge, partCount, partWarning } from "../lib/exportedges";
import { downloadNote, partFacts } from "../lib/downloadnote";
import { exportByteNote, exportNotice } from "../lib/exportbytes";
import { wheelIntent, wheelIsHorizontal } from "../lib/wheel";
import { tabMark } from "../lib/tabmarks";
import {
  PART_FORMATS,
  batchProgress,
  emptyBatch,
  encodingOptionsFor,
  exportParts,
  nextPart,
  partFileName,
  partsColumnOrder,
  partsColumnsParam,
  partAt,
  partsLead,
  pendingParts,
  quickPartLinks,
  recordPartDone,
  recordPartFailed,
  zipPackLabel,
  type BatchState,
} from "../lib/exportparts";
import { FIRST_RUN_STEPS, dismissFirstRun, loadFirstRunDismissed, showFirstRun } from "../lib/firstrun";
import { discardJournal } from "../lib/api";
import {
  discardArmedTitle,
  discardLabel,
  staleJournalChoices,
  staleJournalSentence,
  type StaleJournalFacts,
} from "../lib/stalejournal";
import { freshness } from "../lib/freshness";
import { restoredScrollTop } from "../lib/gridscroll";
import { selectionClearedByViewChange } from "../lib/viewchange";
import { busyReason, columnsReason } from "../lib/disabledreason";
import {
  changedElsewhere as changedElsewhereDetected,
  bothChangedSentence,
  changedElsewhereSentence,
  sourceChangedSentence,
  shouldProbe,
} from "../lib/focusprobe";
import { editCoordinateAdvice, type EditCoordinateFix } from "../lib/editcoords";
import { isErrorNotice, nextNoticeSeq, noticeStartsTimer } from "../lib/notice";
import { nextScrollLeft, opensEditor, ownsKeys, startsSelection } from "../lib/keys";
import { overflowEdges, overflowHint } from "../lib/scrollcue";
import { cancelStagedMessage, previewKeyAction, stagedNotice } from "../lib/sheetstate";
import {
  canStartExport,
  exportBlockedReason,
  exportCommandLine,
  exportDoneLabel,
  exportProgressLabel,
} from "../lib/exportpreview";
import { exportRefusalText } from "../lib/api";
import { cappedExportRefusal } from "../lib/cappedexport";
import { EXPORT_LIMIT } from "../lib/filteredexport";
import {
  loadPartLimit,
  PART_LIMITS,
  partLimitLabel,
  savePartLimit,
} from "../lib/exportlimit";
import {
  clearArmed,
  clearPrompt,
  load as loadActivity,
  hasLiveEdit,
  markWithdrawn,
  record as recordActivity,
  save as saveActivity,
  summary as activitySummary,
  type ActivityEntry,
} from "../lib/activitylog";
import { loadHistory, pushView, saveHistory, viewLabel, type HistoryMap, type ViewEntry } from "../lib/viewhistory";
import { aliasFor, displayName, loadAliases, saveAliases, setAlias, type AliasMap } from "../lib/colalias";
import { AliasDialog } from "./AliasDialog";
import { NameViewDialog } from "./NameViewDialog";
import { badgeTitle, kindLabel, typeBadge, typeCopyLabel, typeCopyText } from "../lib/coltype";
import {
  effectiveKind,
  loadTypeOverrides,
  overrideFor,
  overrideLabel,
  saveTypeOverrides,
  setTypeOverride,
} from "../lib/typecoverride";
import { findNamed, loadNamed, removeNamed, saveNamed, upsertNamed, type NamedMap } from "../lib/namedviews";
import { describeClause, describeValueList, keepOnly, removeClause } from "../lib/filterchips";
import { VALUE_OPTIONS, buildValueFilter, sampledValueSource, valueOptions } from "../lib/valuefilter";
import { buildFilterCsv } from "../lib/filtercsv";
import { badgeText, countsFromPairs, type ClauseCounts } from "../lib/filterbadges";
import { funnelLabel, headerHint } from "../lib/a11y";
import { ariaSortFor } from "../lib/sorta11y";
import { lockBadgeTitle } from "../lib/widthlock";
import { heightHint, widthHint } from "../lib/resizehint";
import { exportSelectionRows, selectedSorted, selectionSummary, toggleRange, toggleRow } from "../lib/rowselection";
import { buildSelectionCsv } from "../lib/selectioncsv";
import { ExportNameDialog } from "./ExportNameDialog";
import { ImageColumnDialog } from "./ImageColumnDialog";
import { ResetViewDialog } from "./ResetViewDialog";
import { HiddenColumnsDialog } from "./HiddenColumnsDialog";
import { ResetSizeDialog } from "./ResetSizeDialog";
import { sizeResetDone } from "../lib/sizeconfirm";
import { resetSummary } from "../lib/viewreset";
import { IMAGE_COLUMN_KEY, isImageUrl, parseImageColumns } from "../lib/images";
import { EXPORT_NAME_KEY, DEFAULT_TEMPLATE, resolveTemplate, sheetStem } from "../lib/exportname";
import { AUTOFIT_SAMPLE, autofitSummary, autofitWidths } from "../lib/autofit";
import { columnFitHint } from "../lib/columndblclick";
import { cellStatus, statusFields } from "../lib/cellstatus";
import { editLines, editSummary, pushEdit, type EditEntry } from "../lib/edithistory";
import { isMultiCell, rangeFields, rangeShape } from "../lib/selectionrange";
import { copyCount, copyHistoryHint, copySummary, pushCopy, type CopyEntry } from "../lib/copyhint";
import { bumpCancel, cancelNotice, cancelSummary } from "../lib/cancelhint";
import { resetWidthCount, widthResetNotice } from "../lib/widthreset";
import { freezeLabel } from "../lib/freezehint";
import { clearJumpNotice } from "../lib/jumpnav";
import { DeleteViewDialog } from "./DeleteViewDialog";
import { deleteViewDone } from "../lib/viewdelete";
import { viewPreview } from "../lib/viewpreview";
import { viewCountLine, viewSelectLabel } from "../lib/viewcount";
import { suggestViewName } from "../lib/viewdefault";
import { duplicateClauses, duplicateHint, duplicateValues } from "../lib/duplicates";
import { clausesWithoutColumn, columnFilterText } from "../lib/columncopy";
import {
  frequencyCopyText,
  frequencyHint,
  FREQUENCY_LIMIT,
  valuesCopyHint,
  valuesCopyText,
  VALUE_COPY_LIMIT,
} from "../lib/columnvalues";
import { loadFilterModes, modeFor, modeHint, modeLabel, modeParam, saveFilterMode, type FilterMode } from "../lib/filterlogic";
import { focusColumn, focusLabel, restoreLabel } from "../lib/focuscols";
import { COLUMN_ORDER_KEY, applyOrder, moveColumn } from "../lib/columnorder";
import { rowDetail } from "../lib/rowdetail";
import { RowDetailPanel } from "./RowDetailPanel";
import { loadStyles, saveStyles, setStyle, styleFor, type StyleStore } from "../lib/columnstyle";
import { applyStyleBatch, batchLabel, targetColumns } from "../lib/stylebatch";
import {
  FROZEN_ROW_OPTIONS,
  clampFrozenRows,
  frozenLabel,
  frozenTop,
  rowSplit,
} from "../lib/frozenrows";
import { stats as fetchStats, type SampledColumn } from "../lib/api";
import {
  clearStoredWidth,
  dragWidth,
  isWidthLocked,
  lockWidth,
  loadWidths,
  saveWidthsBounded,
  setStoredWidth,
  storedWidths,
} from "../lib/resize";
import { isEmptyView, loadStore, nextViewStore, viewFor, type ViewStore } from "../lib/viewstate";
import {
  blockedNotice,
  canMutate,
  isLocked,
  loadLocked,
  lockLabel,
  saveLocked,
  toggleLock,
} from "../lib/protection";
import { formatValue, ruleFor, type NumberRule } from "../lib/numberformat";
import { FilterDialog } from "./FilterDialog";
import { SortDialog } from "./SortDialog";
import { PivotDialog } from "./PivotDialog";
import { ContextMenu } from "./ContextMenu";
import { ValidateFormDialog } from "./ValidateFormDialog";
import { GateDialog } from "./GateDialog";
import { SnapshotCompareDialog } from "./SnapshotCompareDialog";
import { ReportBuilderDialog } from "./ReportBuilderDialog";
import { FormulaColumnDialog } from "./FormulaColumnDialog";
import { ColumnPeekDialog } from "./ColumnPeekDialog";
import { isFinished, jobLine, warmed } from "../lib/jobs";
import { previewLines, previewSummary, previewTruncated } from "../lib/exportview";
import { kindCounts, kindOf, toggleKind, type Kind } from "../lib/kinds";
import {
  effectiveRowHeight,
  loadDensity,
  rowHeightFor,
  saveDensity,
  type Density,
} from "../lib/density";
import {
  hiddenFor,
  loadHidden,
  saveHidden,
  setHiddenFor,
  toggleVisible,
  visibleColumns,
} from "../lib/columns";
import { describeError, formatError } from "../lib/errors";

interface Query {
  where: string;
  order: string;
}

interface Selection {
  row: number;
  col: number;
}

function loadColumnNotes(): ColumnNoteStore {
  try {
    return parseColumnNotes(localStorage.getItem(COL_NOTES_V1));
  } catch {
    return {};
  }
}

function persistColumnNotes(store: ColumnNoteStore): void {
  try {
    localStorage.setItem(COL_NOTES_V1, JSON.stringify(store));
  } catch {
    // Notes remain usable for this session.
  }
}

function loadSizeTemplates(): SizeTemplateMap {
  try {
    return parseSizeTemplates(localStorage.getItem(SIZE_TEMPLATES_V1));
  } catch {
    return {};
  }
}

function persistSizeTemplates(map: SizeTemplateMap): void {
  try {
    localStorage.setItem(SIZE_TEMPLATES_V1, JSON.stringify(map));
  } catch {
    // Templates remain usable for this session.
  }
}

function loadImageColumns(): Record<string, string> {
  try {
    return parseImageColumns(localStorage.getItem(IMAGE_COLUMN_KEY));
  } catch {
    return {};
  }
}

function persistImageColumns(store: Record<string, string>): void {
  try {
    localStorage.setItem(IMAGE_COLUMN_KEY, JSON.stringify(store));
  } catch {
    // Image column remains usable for this session.
  }
}

function loadExportName(): string {
  try {
    return localStorage.getItem(EXPORT_NAME_KEY) || DEFAULT_TEMPLATE;
  } catch {
    return DEFAULT_TEMPLATE;
  }
}

function persistExportName(template: string): void {
  try {
    localStorage.setItem(EXPORT_NAME_KEY, template);
  } catch {
    // Template remains usable for this session.
  }
}

function loadFilterFavs(): FilterFavMap {
  try {
    return parseFilterFavs(localStorage.getItem(FILTER_FAV_V1));
  } catch {
    return {};
  }
}

function persistFilterFavs(map: FilterFavMap): void {
  try {
    localStorage.setItem(FILTER_FAV_V1, JSON.stringify(map));
  } catch {
    // Favourites remain usable for this session.
  }
}

function loadColumnGroups(): ColumnGroupMap {
  try {
    return parseGroups(localStorage.getItem(COL_GROUPS_V1));
  } catch {
    return {};
  }
}

function persistColumnGroups(map: ColumnGroupMap): void {
  try {
    localStorage.setItem(COL_GROUPS_V1, JSON.stringify(map));
  } catch {
    // Groups remain usable for this session.
  }
}

function loadCellRules(path: string): string[] {
  try {
    const store = JSON.parse(localStorage.getItem(CELL_RULES_V1) ?? "{}") as CellRuleStore;
    return Array.isArray(store[path]) ? store[path] : [];
  } catch {
    return [];
  }
}

function saveCellRules(path: string, rules: string[]): void {
  try {
    const store = JSON.parse(localStorage.getItem(CELL_RULES_V1) ?? "{}") as CellRuleStore;
    localStorage.setItem(CELL_RULES_V1, JSON.stringify({ ...store, [path]: rules }));
  } catch {
    // Rules remain active for this session.
  }
}

function loadPrintConfig(path: string): PrintConfig {
  try {
    return parsePrintStore(localStorage.getItem(PRINT_STORE_V1))[path] ?? defaultPrintConfig(path);
  } catch {
    return defaultPrintConfig(path);
  }
}

function savePrintConfig(path: string, config: PrintConfig): void {
  try {
    const store = parsePrintStore(localStorage.getItem(PRINT_STORE_V1));
    localStorage.setItem(PRINT_STORE_V1, JSON.stringify({ ...store, [path]: config }));
  } catch {
    // Printing still works this session.
  }
}

function loadWorkspaces(): WorkspaceMap {
  try {
    return parseWorkspaces(localStorage.getItem(WORKSPACE_STORE_V1));
  } catch {
    return {};
  }
}

function persistWorkspaces(map: WorkspaceMap): void {
  try {
    localStorage.setItem(WORKSPACE_STORE_V1, JSON.stringify(map));
  } catch {
    // The dialog still works for this session if storage is unavailable.
  }
}

function readFrozen(path: string): string[] | null {
  try {
    const store = parseFrozenStore(localStorage.getItem(FROZEN_STORE_V1));
    return frozenFor(store, path);
  } catch {
    return null;
  }
}

function readFrozenRows(path: string): number {
  try {
    return frozenRowsFor(parseFrozenRows(localStorage.getItem(FROZEN_ROWS_V1)), path) ?? 0;
  } catch {
    return 0;
  }
}

function writeFrozenRows(path: string, rows: number): void {
  try {
    const store = parseFrozenRows(localStorage.getItem(FROZEN_ROWS_V1));
    localStorage.setItem(FROZEN_ROWS_V1, JSON.stringify(setFrozenRowsFor(store, path, rows)));
  } catch {
    // Freezing still works for this session; storage can be unavailable.
  }
}

function writeFrozen(path: string, columns: string[]): void {
  try {
    const store = parseFrozenStore(localStorage.getItem(FROZEN_STORE_V1));
    localStorage.setItem(FROZEN_STORE_V1, JSON.stringify(setFrozenFor(store, path, columns)));
  } catch {
    // Freezing still works for this session; storage can be unavailable.
  }
}

/**
 * Why `archive=zip` cannot serve what is on screen, or `null` when it can.
 *
 * The archive endpoint packs a plain copy of the whole sheet: it refuses `where`/`order`,
 * picked columns, a format other than CSV and any transcoding, each with a 400. A pack
 * button that stays enabled through those settings can only promise a file the server will
 * never write, so the refusal is computed from the same state the URL would carry and shown
 * before the click — never as a silent downgrade to "whatever still works".
 */
function zipRefusal(options: {
  scope: ExportScope;
  format: string;
  /** The picked subset, `null` for the whole sheet — the shape `partsColumns` holds. */
  columns: string[] | null;
  allColumns: string[];
  encoding: string;
}): string | null {
  // The refusal has to answer the reader's actual question: they filtered, and now they cannot pack.
  // Telling them only what the packer dislikes leaves "so how do I get all 200,000 rows?" unanswered —
  // the volume buttons next to it do exactly that, so the sentence points at them.
  if (hasFilter(options.scope)) {
    return "打包只能装未筛选的整表。筛到 200,000 行这种结果也能全部导出：用下面的卷按钮逐卷下载，每一卷都按当前筛选，或先清掉筛选再打包";
  }
  if (options.format !== "csv") {
    return `打包只写 CSV 分卷，当前格式是 ${options.format.toUpperCase()}：换成 CSV，或逐卷下载`;
  }
  if (partsColumnsParam(options.columns ?? options.allColumns, options.allColumns)) {
    return "打包只支持整表的全部列：已选了部分列，清掉选列，或逐卷下载";
  }
  if ((options.encoding || "utf-8").toLowerCase() !== "utf-8") {
    return `打包只写 UTF-8 字节，当前编码是 ${options.encoding.toUpperCase()}：换成 UTF-8，或逐卷下载`;
  }
  return null;
}

/**
 * The raw body of a refused pack request. It stays raw on purpose: `zipFailureText` owns the
 * parsing, so the same sentence and hint rules apply here as on the export and report paths.
 */
async function zipRefusalDetail(response: Response): Promise<string | null> {
  try {
    const text = await response.text();
    return text.trim() === "" ? null : text;
  } catch {
    // A broken stream still gets a status-shaped sentence from the caller.
    return null;
  }
}

type LoadState = "idle" | "loading" | "ready" | "error";

export interface CellEditRequest {
  row: number;
  col: number;
  value: string;
  nonce: number;
}

interface Props {
  path: string;
  /** A view restored from a shared link; applied on first mount only. */
  initialQuery?: { where: string; order: string };
  /** Reports the selected cell so a formula bar can show its address and text. */
  onActive?: (active: { row: number; col: number; column: string; value: string }) => void;
  /** Opens the help overlay on a search, for the screens where people get stuck. */
  onHelp?: (query: string) => void;
  /** Reports what the tab should say about this sheet (筛选 / 已改 N). */
  onMark?: (mark: { label: string; title: string }) => void;
  /** A commit typed into the formula bar; applied through preview -> apply. */
  commitCell?: CellEditRequest | null;
  /** Shared command registry so the top menu bar can drive this table. */
  commands?: { current: Record<string, (arg?: string) => void> | null };
  /** Open a derived file produced by a cleaning job. */
  onOpenFile?: (path: string) => void;
  /** Open the help panel with a query, so an error can hand its own sentence over. */
  onOpenHelp?: (query: string) => void;
  /** Open a right-hand drawer (统计/图表…). The shell owns which one is open. */
  onPanel?: (panel: string) => void;
  /** 「目录体检」的对话框归外壳所有，这里只把点击交回去（首屏那一步用）。 */
  onFolderHealth?: () => void;
  /** Reports how many rows the current view would export, so the menu can say so. */
  onRows?: (info: { rows: number; exact: boolean }) => void;
  /** Reports staged-but-unapplied edits, so closing the tab can warn first. */
  onStaged?: (count: number) => void;
  /** Prefix for cell ids; the compare strip passes its own so ids stay unique. */
  scope?: string;
}

export function DataTable({
  path,
  initialQuery,
  onActive,
  commitCell,
  commands,
  onOpenFile,
  onOpenHelp,
  onPanel,
  onFolderHealth,
  onRows,
  onStaged,
  onHelp,
  onMark,
  scope = "cell",
}: Props) {
  const cacheRef = useRef(new WindowCache(64));
  // With a filter, a page row is not a file row. `/rows?rowIds=1` answers with the
  // real 0-based file rows for exactly the rows it returned, so an edit can address
  // the cell the user sees instead of the Nth row of the file.
  const rowIdsRef = useRef(new Map<number, number>());
  // `false` once a serve answers "unknown parameter rowIds" — the grid then keeps
  // working against that binary, just without file-row addressing.
  const rowIdsSupported = useRef(true);
  // The same record the log keeps on disk, mirrored in state so the status bar can
  // show it without a reload.
  const [activity, setActivity] = useState<ActivityEntry[]>(() => loadActivity());
  // While an export is being prepared the menu shows it, and a second click is ignored:
  // a 5,000,000-row download looks "dead" for a second, and users click again.
  const [exporting, setExporting] = useState<string | null>(null);
  const exportStartedAt = useRef<number | null>(null);
  // `清空操作记录` is armed by the first click and only fires on the second: the log
  // holds file paths and filters, so it should not disappear by a mis-click.
  const clearAskedAt = useRef<number | null>(null);
  // After the download starts (or the bytes arrive) the status bar says so once, so
  // "did my export work?" has an answer without opening the downloads panel.
  const [exportDone, setExportDone] = useState<string | null>(null);
  const [exportCommand, setExportCommand] = useState("");
  const exportDoneTimer = useRef<number | null>(null);
  const pendingRef = useRef(new Set<number>());
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const [state, setState] = useState<LoadState>("idle");
  const [error, setError] = useState<{ message: string; hint: string }>({ message: "", hint: "" });
  const [schema, setSchema] = useState<SchemaResponse | null>(null);
  const [journal, setJournal] = useState<JournalResponse | null>(null);
  const [detail, setDetail] = useState<CellResponse | null>(null);
  const [exportRows, setExportRows] = useState<Record<string, string>[] | null>(null);
  // "The endpoint stops at 100,000 rows — then what?" answered with the volumes themselves.
  const [partsOpen, setPartsOpen] = useState(false);
  // IQ: which columns go in every volume, and how the batch is going.
  const [partsColumns, setPartsColumns] = useState<string[] | null>(null);
  const [batch, setBatch] = useState<BatchState>(emptyBatch());
  // With fifty volumes the list is long; a reader who knows the number types it instead of scrolling.
  const [partWanted, setPartWanted] = useState("");
  const [batchRunning, setBatchRunning] = useState(false);
  const [partsFormat, setPartsFormat] = useState<"csv" | "tsv" | "xlsx" | "json" | "ndjson">("csv");
  const [partsEncoding, setPartsEncoding] = useState("utf-8");
  // How many rows go into one volume. The single-file export stops at the reading cap,
  // but a volume is a file the user keeps, so "fewer, bigger files" is a fair request.
  const [partsLimit, setPartsLimit] = useState(() => loadPartLimit(globalThis.localStorage ?? null));
  const [total, setTotal] = useState(0);
  const [totalExact, setTotalExact] = useState(true);
  const [version, setVersion] = useState(0);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(640);
  const [density, setDensity] = useState<Density>(() => loadDensity());
  const [manualHeight, setManualHeight] = useState<number | null>(
    () => loadHeights()[path] ?? null,
  );
  // `configuredHeight` is what the style asks for; `rowHeight` is what scroll maths
  // must use, so a measured row (once rendered) takes over.
  // Which edges of the sheet still hide columns: a wide table otherwise just stops,
  // and the user has no way to know more columns exist.
  const [overflow, setOverflow] = useState({ left: false, right: false });

  const configuredHeight = manualHeight ?? rowHeightFor(density);
  const measuredRow = useRef(0);
  const [measuredTick, setMeasuredTick] = useState(0);
  const rowHeight = useMemo(
    () => effectiveRowHeight(configuredHeight, measuredRow.current),
    // `measuredRow` is a ref; the tick is what re-runs this after a new measurement.
    [configuredHeight, density, manualHeight, total, measuredTick],
  );
  // The browser stops scrolling a single container at ~33.5M px, so a 5M-row sheet gets a
  // map from pixels to rows instead of one pixel per pixel. Below the cap this is false and
  // every expression that reads it takes the branch it took before.
  const compressed = isCompressed(total, rowHeight);
  const [selection, setSelection] = useState<Selection | null>(null);
  // Who owns the keyboard focus: the box itself, one of its controls (header funnel,
  // cell editor…), or nobody. The ring is only for the first case.
  const [gridFocusOwner, setGridFocusOwner] = useState<"grid" | "child" | "none">("none");
  const [draft, setDraft] = useState<string | null>(null);
  const [original, setOriginal] = useState("");
  const [preview, setPreview] = useState<EditPreview | null>(null);
  const [pendingOps, setPendingOps] = useState<string | null>(null);

  // Keep the measured row height current: density changes and font loads both move it.
  useEffect(() => {
    const node = scrollRef.current?.querySelector(".grid tbody tr:not(.spacer)");
    if (!(node instanceof HTMLElement)) return;
    const height = node.getBoundingClientRect().height;
    if (height > 0 && Math.abs(height - measuredRow.current) > 0.01) {
      measuredRow.current = height;
      setMeasuredTick((tick) => tick + 1);
    }
  }, [configuredHeight, total, scrollTop, density]);

  // One cheap request per sheet: the file's own encoding, for the status line.
  // Switching tabs must not carry the previous sheet's notice or its 撤销 with it. The write notice
  // belongs to the file that was written: leaving it on screen let someone on an untouched sheet press
  // 撤销 and take back an edit made in the other tab, while the sentence still said 已撤销上一步.
  useEffect(() => {
    setNoticeText("");
    setNoticeSticky(false);
    setNoticeRetry(() => null);
    setNoticeUndo(null);
    setNoticeSeq((previous) => nextNoticeSeq(previous));
  }, [path]);

  useEffect(() => {
    if (!path) {
      setSourceEncoding("");
      return;
    }
    let alive = true;
    setSheetError("");
    sheet(path, delimParam)
      .then((meta) => {
        if (!alive) return;
        setSourceEncoding(meta.encoding ?? "");
        setDetectedDelimiter(meta.delimiter ?? "");
        // A header that decodes to replacement characters is a mixed-encoding file; say so once,
        // where the encoding chip already sits, instead of letting the grid show tofu silently.
        const hint = misdecodedHint((meta.columns ?? []).join("，"), meta.encoding ?? "");
        if (hint) setNotice(hint, true);
        // 这条编辑记录比这张表还旧：很可能不属于它（12-16 实测：界面读出 X1,999，而磁盘是 X1,7）。
        setStaleJournal(
          meta.journalStale && (meta.operations ?? 0) > 0
            ? {
                operations: meta.operations ?? 0,
                journalMtime: Number(meta.journalMtime ?? 0),
                baseMtime: Number(meta.baseMtime ?? 0),
              }
            : null,
        );
      })
      .catch((problem: unknown) => {
        // Not a banner: the empty state below explains it where the rows would have been.
        if (!alive) return;
        setSourceEncoding("");
        setSheetError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  // Staged edits are not in the file yet: the shell asks before a tab is closed.
  useEffect(() => {
    // `pendingOps` holds the staged operation string; one staging round is one edit.
    // A draft is also unsaved work: a value typed into a cell but not committed lives only in
    // this component, so closing the tab loses it just like a previewed edit would.
    onStaged?.(pendingOps || draft !== null ? 1 : 0);
  }, [pendingOps, onStaged]);
  const [pendingRange, setPendingRange] = useState<{ ops: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNoticeText] = useState("");
  // Which journalled change the notice is talking about, so it can offer that undo.
  const [noticeUndo, setNoticeUndo] = useState<UndoSubject | null>(null);
  // A counter separate from the text: showing the same sentence twice must still restart
  // the countdown, and React would skip the effect if only the text were watched.
  const [noticeSeq, setNoticeSeq] = useState(0);
  // A failure stays on screen until it is read: four seconds is enough for "已复制", not for a
  // sentence that explains why a job stopped. `noticeSticky` keeps error lines up, the same way
  // the error state already does.
  const [noticeSticky, setNoticeSticky] = useState(false);
  // A failed job can be retried with the same arguments; the notice carries that closure so the
  // reader does not have to reopen a dialog and re-enter what they already typed.
  const [noticeRetry, setNoticeRetry] = useState<(() => void) | null>(null);
  const [noticeRetryLabel, setNoticeRetryLabel] = useState("重试");
  const [noticeExtra, setNoticeExtra] = useState<{ label: string; run: () => void } | null>(null);
  const setNotice = useCallback(
    (
      text: string,
      sticky = false,
      retry: (() => void) | null = null,
      retryLabel = "重试",
      extra: { label: string; run: () => void } | null = null,
    ) => {
      setNoticeText(text);
      setNoticeSticky(sticky);
      setNoticeRetry(() => retry);
      setNoticeRetryLabel(retryLabel);
      setNoticeExtra(extra);
      setNoticeSeq((previous) => nextNoticeSeq(previous));
    },
    [],
  );
  const [coordinateFix, setCoordinateFix] = useState<EditCoordinateFix | null>(null);

  // Feedback is transient: it must neither pile up nor take table height. A line that
  // carries an undo, an error or progress is not transient — it waits for the user.
  useEffect(() => {
    if (!noticeStartsTimer(notice)) return;
    const life = noticeLife({
      hasUndo: noticeUndo !== null,
      isError: state === "error" || noticeSticky,
      busy,
    });
    if (life.autoDismissMs === null) return;
    const timer = setTimeout(() => setNoticeText(""), life.autoDismissMs);
    return () => clearTimeout(timer);
  }, [notice, noticeSeq, noticeUndo, busy, state, noticeSticky]);
  const [filterDialog, setFilterDialog] = useState<string | null>(null);
  const [sortOpen, setSortOpen] = useState(false);
  const [pivotOpen, setPivotOpen] = useState(false);
  const [validateOpen, setValidateOpen] = useState(false);
  const [gateOpen, setGateOpen] = useState(false);
  const [snapshotOpen, setSnapshotOpen] = useState(false);
  const [reportOpen, setReportOpen] = useState(false);
  const [formulaOpen, setFormulaOpen] = useState(false);
  const [formulaSeed, setFormulaSeed] = useState<string | null>(null);
  const [peekColumn, setPeekColumn] = useState<string | null>(null);
  const [files, setFiles] = useState<string[]>([]);
  const [widthMemory, setWidthMemory] = useState<WidthMemory>({});
  const [autofit, setAutofit] = useState(true);

  useEffect(() => {
    let alive = true;
    listFiles(".")
      .then((result) => {
        if (alive) setFiles(result.files.map((entry) => entry.path).filter((name) => name !== path));
      })
      .catch(() => setFiles([]));
    return () => {
      alive = false;
    };
  }, [path]);
  const [cellMenu, setCellMenu] = useState<{ x: number; y: number; row: number; col: number } | null>(null);
  // 列头：右键菜单 + 行内改名。两个动作都写 journal，所以撤销走同一条 `undo` 路径。
  const [columnMenu, setColumnMenu] = useState<{ x: number; y: number; column: string } | null>(null);
  const [renamingColumn, setRenamingColumn] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [confirmDropColumn, setConfirmDropColumn] = useState<string | null>(null);
  const [advanced, setAdvanced] = useState(false);
  const [sampledColumns, setSampledColumns] = useState<SampledColumn[]>([]);
  const [manualWidths, setManualWidths] = useState<{ [column: string]: number }>(() =>
    storedWidths(loadWidths(), path),
  );
  const savedView =
    initialQuery ??
    (() => {
      const remembered = viewFor(VIEW_STORE, path);
      return remembered && !isEmptyView(remembered) ? remembered : null;
    })();
  const [whereDraft, setWhereDraft] = useState(savedView?.where ?? "");
  const [orderDraft, setOrderDraft] = useState(savedView?.order ?? "");
  const [query, setQuery] = useState<Query>({
    where: savedView?.where ?? "",
    order: savedView?.order ?? "",
  });
  const [matched, setMatched] = useState<number | null>(null);
  // What the file itself is encoded as: the grid shows decoded text, so without this a GBK
  // sheet and a UTF-8 one look identical right up to the moment someone else opens the copy.
  const [sourceEncoding, setSourceEncoding] = useState<string>("");
  // A 0-byte file has no header: `/sheet` refuses it outright, and "共 0 行" alone would
  // look like an ordinary empty table.
  const [sheetError, setSheetError] = useState("");
  const [detectedDelimiter, setDetectedDelimiter] = useState("");
  // How long the current load has been going: the loading line moves with it, so a slow
  // first paint does not look like a hang.
  const [busyStartedAt, setBusyStartedAt] = useState(0);
  const [loadStartedAt, setLoadStartedAt] = useState(() => Date.now());
  const [nowTick, setNowTick] = useState(() => Date.now());
  // A semicolon or tab file that guessed wrong shows up as one tall column; this is the
  // way out of that, remembered per sheet.
  const [delim, setDelim] = useState(() => loadDelimiter(path));
  useEffect(() => {
    setDelim(loadDelimiter(path));
  }, [path]);
  const delimParam = delim === "auto" ? undefined : delim;

  // A dimmed button is not feedback: the clock says the click landed and the backend is
  // still working.
  useEffect(() => {
    if (!busy) {
      setBusyStartedAt(0);
      return;
    }
    const started = Date.now();
    setBusyStartedAt(started);
    setNowTick(started);
    const timer = setInterval(() => setNowTick(Date.now()), 500);
    return () => clearInterval(timer);
  }, [busy]);

  useEffect(() => {
    if (state !== "loading") {
      setLoadedAt(Date.now());
    }
    if (state === "ready" && savedScroll.current !== null) {
      const node = scrollRef.current;
      if (node) {
        const saved = savedScroll.current;
        // 读的是哪一行，要按当前的行高映射算回来（压缩视图不是线性映射）。
        const savedRow = compressed ? rowFromScrollTop(saved, total, rowHeight) : Math.floor(saved / rowHeight);
        node.scrollTop = restoredScrollTop(saved, node.scrollHeight - node.clientHeight, savedRow, total);
        setScrollTop(node.scrollTop);
      }
      savedScroll.current = null;
    }
  }, [state]);

  // 30 秒一跳，只为了让「几分钟前」这个字自己往前走；不打服务器（那不是轮询）。
  useEffect(() => {
    const timer = setInterval(() => setAgeTick(Date.now()), 30_000);
    return () => clearInterval(timer);
  }, []);

  useEffect(() => {
    if (state !== "loading") return;
    const started = Date.now();
    setLoadStartedAt(started);
    setNowTick(started);
    const timer = setInterval(() => setNowTick(Date.now()), 500);
    return () => clearInterval(timer);
  }, [state, path, delim]);
  const [searchTerm, setSearchTerm] = useState("");
  const [searchHit, setSearchHit] = useState<number | null>(null);
  const [findOpen, setFindOpen] = useState(false);
  const [hitsTruncated, setHitsTruncated] = useState(false);
  const [goOpen, setGoOpen] = useState(false);
  const [colMenu, setColMenu] = useState<{ column: string; x: number; y: number } | null>(null);
  const [formatOpen, setFormatOpen] = useState(false);
  const [ruleManagerOpen, setRuleManagerOpen] = useState(false);
  const [nameManagerOpen, setNameManagerOpen] = useState(false);
  const [presetOpen, setPresetOpen] = useState(false);
  const [pageOpen, setPageOpen] = useState(false);
  const [freezePaneOpen, setFreezePaneOpen] = useState(false);
  const [rangeOpen, setRangeOpen] = useState(false);
  const [pageStore, setPageStore] = useState(() => loadPageSetupStore());
  const [presetStore, setPresetStore] = useState(() => loadPresetStore());
  const [nameStore, setNameStore] = useState<NameStore>(() => loadNameStore());
  const [numberOpen, setNumberOpen] = useState(false);
  const [numberRules, setNumberRules] = useState<NumberRule[]>([]);
  const [locked, setLocked] = useState(false);
  // The lock's single source of truth is storage: a React mirror can drift (a tab
  // restored while another one toggled), and a drifted mirror refuses edits on an
  // unlocked sheet. Reading it at the gate keeps every mutation honest.
  const sheetLocked = () => isLocked(loadLocked(), path);
  // The file row behind a page row — the identity every write must use.
  const fileRow = (row: number) => rowIdsRef.current.get(row) ?? row;

  // Tell the shell how many rows this view holds: the export menu labels itself with
  // it, so "0 行" is visible before a file is written.
  useEffect(() => {
    onRows?.({ rows: total, exact: totalExact });
  }, [total, totalExact, onRows]);

  // Keep a short record of what just happened: the grid is the only other evidence,
  // and "did my filter/export apply?" should not require DevTools.
  // An export that would write an empty file is refused before the download starts:
  // "0 行" in the label is a warning, a click that silently downloads is a trap.
  // One path for every file export: guard, record, open. Adding a format later means
  // registering one more name, not re-implementing the guard.
  const runExport = (
    format: "csv" | "tsv" | "xlsx" | "json" | "ndjson",
    encoding?: string,
    limit?: number,
  ) => {
    if (exportBlocked()) return;
    // The one-file exports stop at EXPORT_LIMIT. When the current result is larger, a file
    // that opens fine but silently holds only the first slice is the worst kind of surprise:
    // the reader believes they exported the filter. Refuse, name the full path, and make the
    // partial file an explicit choice with its own labelled button.
    const rows = matched ?? total;
    const refusal = cappedExportRefusal(rows, EXPORT_LIMIT);
    if (limit === undefined && refusal) {
      setNotice(
        refusal.message,
        true,
        () => runExport(format, encoding, EXPORT_LIMIT),
        refusal.actionLabel,
        { label: refusal.secondaryLabel, run: () => setPartsOpen(true) },
      );
      return;
    }
    const label = format === "csv" ? "CSV" : format === "xlsx" ? "xlsx" : format.toUpperCase();
    const suffix = encoding ? ` · ${encoding.toUpperCase()}` : "";
    const now = Date.now();
    if (!canStartExport(exportStartedAt.current, now)) {
      setNotice("上一次导出还在准备中，请稍等");
      return;
    }
    exportStartedAt.current = now;
    const url = filteredExportUrl(exportScope, format, undefined, limit, encoding);
    noteActivity("export", `导出 ${label}${suffix} · ${exportCaption(exportScope)}`, url);
    setExporting(exportProgressLabel(label + suffix, total));
    // Always fetch, never `window.open`: a popup can be blocked (silently), a rejected
    // export lands in the tab as raw JSON, and the server's file name never reaches the
    // disk. Fetching turns a 422 into a sentence and lets `Content-Disposition` name the
    // file, which is also what the volume download does.
    void (async () => {
      try {
        const response = await fetch(url);
        if (!response.ok) {
          const detail = exportRefusalText(response.status, await response.text());
          setNotice(
            detail ?? "导出失败：服务端没有给出可读原因；再导一次，若还失败把这句话发给我们",
            true,
            () => runExport(format, encoding),
          );
          return;
        }
        const blob = await response.blob();
        const href = URL.createObjectURL(blob);
        const anchor = document.createElement("a");
        anchor.href = href;
        const name = exportDownloadName({
          disposition: response.headers.get("content-disposition"),
          path,
          format,
          encoding,
          fromDisposition: filenameFromDisposition,
        });
        anchor.download = name;
        document.body.appendChild(anchor);
        anchor.click();
        document.body.removeChild(anchor);
        setTimeout(() => URL.revokeObjectURL(href), 1000);
        // 「文件在哪」：带上真实文件名 + 浏览器的下载文件夹，用户不必回忆刚才叫什么。
        announceExportDone(exportDoneLabel(label + suffix, total, true, limit, name), url);
      } catch (problem) {
        // The arguments are already in hand here, so the reader does not have to pick the format
        // and encoding again — the notice offers the same export.
        setNotice(`导出失败：${formatError(problem)}`, true, () => runExport(format, encoding));
      } finally {
        setExporting(null);
      }
    })();
  };

  const announceExportDone = (line: string, request: string) => {
    setExportDone(line);
    setExportCommand(exportCommandLine(request, path.split("/").pop() ?? "export.csv"));
    if (exportDoneTimer.current !== null) window.clearTimeout(exportDoneTimer.current);
    exportDoneTimer.current = window.setTimeout(() => setExportDone(null), 6000);
  };

  // Copy the repeatable command, not a screenshot of it: this is what gets pasted into
  // a terminal, a ticket or a message to a colleague.
  // Discarding is a real outcome, not a silent close: say the file is untouched, and
  // keep it in the activity log like any other action.
  // Esc discards, Ctrl/⌘+Enter applies — the panel is the last step of every edit, so
  // it should not require a trip to the mouse.
  useEffect(() => {
    if (!preview) return;
    const onKey = (event: KeyboardEvent) => {
      const action = previewKeyAction(event);
      if (action === null) return;
      event.preventDefault();
      if (action === "discard") {
        discardStaged();
        return;
      }
      if (busy || !preview.wouldApply) {
        setNotice("这次编辑还不能应用：先修正提示里的问题");
        return;
      }
      if (pendingRange) void applyRange();
      else void confirmEdit();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [preview, busy, pendingRange]);

  const discardStaged = () => {
    setPreview(null);
    setPendingOps(null);
    setPendingRange(null);
    setNotice(cancelStagedMessage());
    noteActivity("edit", "放弃这次编辑（文件未改动）");
  };

  const copyExportCommand = async () => {
    try {
      await navigator.clipboard.writeText(exportCommand);
      setNotice("导出命令已复制，可在终端复现这次导出");
    } catch {
      setNotice(`复制失败，可手抄：${exportCommand}`);
    }
  };

  const exportBlocked = () => {
    const reason = exportBlockedReason({ rows: total, exact: totalExact, limit: EXPORT_LIMIT });
    if (reason) {
      setNotice(reason);
      noteActivity("export", "导出被拦下：当前筛选 0 行");
    }
    return reason !== null;
  };

  const noteActivity = (
    kind: "open" | "filter" | "sort" | "export" | "edit",
    detail: string,
    url?: string,
    replay?: { where: string; order: string },
  ) => {
    const next = recordActivity(activity, {
      kind,
      detail,
      at: Date.now(),
      url,
      replay,
      path: replay ? path : undefined,
    });
    saveActivity(next);
    setActivity(next);
  };
  // First-run guidance: dismissed once, never nagging again.
  const [firstRunDismissed, setFirstRunDismissed] = useState(() => loadFirstRunDismissed());
  /** 这张表带着一条「比它还旧」的编辑记录：说出来，别让用户以为那是自己的改动。 */
  const [staleJournal, setStaleJournal] = useState<StaleJournalFacts | null>(null);
  // 丢弃不可撤销：第一次点只把按钮变成反问，第二次才真的删（误点在两个并排按钮之间太容易）。
  const [discardArmed, setDiscardArmed] = useState(false);
  // 「你看到的是什么时候的数据」：只显示年龄，**不轮询、不自动刷新**（12-16 决定）。
  // 实测另一个标签的写入在这里永远看不到，所以「不知道自己看的是旧的」是最后一类静默。
  const [loadedAt, setLoadedAt] = useState(() => Date.now());
  const [ageTick, setAgeTick] = useState(() => Date.now());
  // 「这张表在我看别处的时候被改过吗」：只在**窗口重新获得焦点**时探一次 `/sheet` 的 stamp
  // （实测 6.1 ms、与表大小无关；5 秒节流见 `focusprobe.ts` 的注释）。**不轮询、不自动刷新。**
  const [changedElsewhere, setChangedElsewhere] = useState(false);
  const [changedJournal, setChangedJournal] = useState(false);
  const [changedSource, setChangedSource] = useState(false);
  const knownStamp = useRef<string | null>(null);
  const knownSourceStamp = useRef<string | null>(null);
  const lastProbeAt = useRef(0);
  // 「先不管」要接受的是**这一次**变化，不是每次切窗都再弹一遍。
  const pendingStamp = useRef<string | null>(null);
  const pendingSourceStamp = useRef<string | null>(null);
  // 「重读后要回到哪里」：null = 回顶部；数字 = 恢复到这个像素位置。
  const savedScroll = useRef<number | null>(null);

  const firstRunVisible = showFirstRun({
    hasSheet: path !== "",
    hasFilter: query.where !== "",
    hasOrder: query.order !== "",
    editCount: journal?.count ?? 0,
    dismissed: firstRunDismissed,
  });
  const [barsOn, setBarsOn] = useState(false);
  const [barHidden, setBarHidden] = useState(() => loadBarHidden());
  const [typeOverrides, setTypeOverrides] = useState(() => loadTypeOverrides());
  const [convertOpen, setConvertOpen] = useState(false);
  const [printOpen, setPrintOpen] = useState(false);
  const [printConfig, setPrintConfig] = useState<PrintConfig>(() => loadPrintConfig(path));
  const [exportOpen, setExportOpen] = useState(false);
  // Every control that used to wrap across the top now lives in one drawer, so the
  // grid keeps its height; the menu bar and quick tools open it.
  const [toolsOpen, setToolsOpen] = useState(false);
  const [frozenRows, setFrozenRowsState] = useState(0);
  // Every way of freezing rows (menu cycle, dialog, reset) goes through this setter, so the
  // store cannot drift from what the grid shows.
  const setFrozenRows = (next: number) => {
    setFrozenRowsState(next);
    writeFrozenRows(path, next);
  };
  const [frozenRowStore, setFrozenRowStore] = useState(() => loadRowStore());

  // Frozen rows live with the sheet, so a reload restores the pane.
  useEffect(() => {
    setFrozenRows(rowsFor(frozenRowStore, path));
  }, [path, frozenRowStore]);

  const applyFrozenRows = (count: number) => {
    const next = withRows(frozenRowStore, path, count);
    setFrozenRowStore(next);
    saveRowStore(next);
    setFrozenRows(rowsFor(next, path));
  };
  const [comments, setComments] = useState<CommentStore>(loadComments());
  const [replyStore, setReplyStore] = useState<ReplyStore>(() => loadReplies());
  const [history, setHistory] = useState<ViewEntry[]>(() => loadHistory()[path] ?? []);
  const [aliases, setAliases] = useState<AliasMap>(loadAliases());
  const [aliasTarget, setAliasTarget] = useState<string | null>(null);
  const [named, setNamed] = useState<NamedMap>(loadNamed());
  const [namedSelected, setNamedSelected] = useState("");
  const [nameDialog, setNameDialog] = useState(false);
  const [deleteViewOpen, setDeleteViewOpen] = useState(false);
  const [colStyles, setColStyles] = useState<StyleStore>(loadStyles());
  const [noteTarget, setNoteTarget] = useState<{ row: number; col: number } | null>(null);
  // Row deletes are journalled (so undoable) but still deserve one question.
  const [pendingDeleteRow, setPendingDeleteRow] = useState<number | null>(null);

  const [headerHeight, setHeaderHeight] = useState(28);
  const headRef = useRef<HTMLTableSectionElement | null>(null);
  const [pasteOpen, setPasteOpen] = useState(false);
  const [replaceOpen, setReplaceOpen] = useState(false);
  const [cleanOpen, setCleanOpen] = useState(false);
  const [freezeOpen, setFreezeOpen] = useState(false);
  const [workspaceOpen, setWorkspaceOpen] = useState(false);
  const [commentsOpen, setCommentsOpen] = useState(false);
  const [dictionaryOpen, setDictionaryOpen] = useState(false);
  const [dateRangeOpen, setDateRangeOpen] = useState(false);
  const [highlight, setHighlight] = useState<HighlightPick | null>(null);
  const [cellRules, setCellRules] = useState<string[]>(() => loadCellRules(path));
  const [cellRulesOpen, setCellRulesOpen] = useState(false);
  const [importOpen, setImportOpen] = useState(false);
  const [multiSummaryOpen, setMultiSummaryOpen] = useState(false);
  const [bundleOpen, setBundleOpen] = useState(false);
  const [linksOpen, setLinksOpen] = useState(false);
  const [histogramOpen, setHistogramOpen] = useState(false);
  const [sparklines, setSparklines] = useState(false);
  const [timelineOpen, setTimelineOpen] = useState(false);
  const [qualityOpen, setQualityOpen] = useState(false);
  const [outlierOpen, setOutlierOpen] = useState(false);
  const [outlierMark, setOutlierMark] = useState<{ column: string; bounds: OutlierBounds } | null>(null);
  const [columnGroups, setColumnGroups] = useState<ColumnGroupMap>(() => loadColumnGroups());
  const [groupsOpen, setGroupsOpen] = useState(false);
  const [favs, setFavs] = useState<FilterFavMap>(() => loadFilterFavs());
  const [favsOpen, setFavsOpen] = useState(false);
  const [sizes, setSizes] = useState<SizeTemplateMap>(() => loadSizeTemplates());
  const [sizesOpen, setSizesOpen] = useState(false);
  const [selectedRows, setSelectedRows] = useState<Set<number>>(() => new Set());
  const [jumpHistory, setJumpHistory] = useState<JumpEntry[]>([]);
  const [resizeHint, setResizeHint] = useState<{ label: string; x: number; y: number } | null>(null);
  const [clauseCounts, setClauseCounts] = useState<ClauseCounts>({});
  const [editHistory, setEditHistory] = useState<EditEntry[]>([]);
  const [copyHistory, setCopyHistory] = useState<CopyEntry[]>([]);
  const [cancelCount, setCancelCount] = useState(0);
  const [nameTemplate, setNameTemplate] = useState<string>(() => loadExportName());
  const [nameOpen, setNameOpen] = useState(false);
  const [imageColumns, setImageColumns] = useState<Record<string, string>>(() => loadImageColumns());
  const [imageOpen, setImageOpen] = useState(false);
  const [resetViewOpen, setResetViewOpen] = useState(false);
  const [hiddenPreviewOpen, setHiddenPreviewOpen] = useState(false);
  const [resetSizeOpen, setResetSizeOpen] = useState(false);
  const rowAnchor = useRef<number | null>(null);
  const [colNotes, setColNotes] = useState<ColumnNoteStore>(() => loadColumnNotes());
  const [notesOpen, setNotesOpen] = useState(false);
  const [workspaces, setWorkspaces] = useState<WorkspaceMap>(() => loadWorkspaces());
  const [rules, setRules] = useState<FormatRule[]>([]);
  const [clauses, setClauses] = useState<string[]>([]);
  const [filterMode, setFilterMode] = useState<FilterMode>(() => modeFor(loadFilterModes(), path));

  useEffect(() => {
    setFilterMode(modeFor(loadFilterModes(), path));
  }, [path]);
  const [frozenColumns, setFrozenColumns] = useState<string[]>([]);
  const [focus, setFocus] = useState<Selection | null>(null);
  const [rangeValue, setRangeValue] = useState("");
  const [replaceColumn, setReplaceColumn] = useState("");
  const [replaceValue, setReplaceValue] = useState("");
  const [rowDraft, setRowDraft] = useState("");
  const [jumpRow, setJumpRow] = useState<number | null>(null);
  const [hits, setHits] = useState<number[]>([]);
  const [sort, setSort] = useState<SortState | null>(() =>
    savedView?.order ? sortFromOrder(savedView.order) : null,
  );
  const [topColumn, setTopColumn] = useState("");
  const [topList, setTopList] = useState<TopValue[]>([]);
  const [topSampled, setTopSampled] = useState(0);
  const [hidden, setHidden] = useState<string[]>([]);
  const [order, setOrder] = useState<string[]>([]);
  const [dragColumn, setDragColumn] = useState<string | null>(null);
  const [detailRow, setDetailRow] = useState<number | null>(null);
  const [filterColumn, setFilterColumn] = useState("");
  const [filterOp, setFilterOp] = useState("=");
  const [filterValue, setFilterValue] = useState("");
  const [renderMs, setRenderMs] = useState(0);

  const loadBlock = useCallback(
    async (block: number) => {
      if (pendingRef.current.has(block)) return;
      pendingRef.current.add(block);
      try {
        const start = block * BLOCK_SIZE;
        const wantsIds =
          rowIdsSupported.current && (query.where.trim() !== "" || query.order.trim() !== "");
        let result: Awaited<ReturnType<typeof fetchRows>>;
        try {
          result = await fetchRows({
            delim: delimParam,
            path,
            start,
            count: BLOCK_SIZE,
            ...modeParam(query.where, filterMode),
            order: query.order || undefined,
            rowIds: wantsIds,
          });
        } catch (problem) {
          if (!wantsIds) throw problem;
          // An older serve refuses the unknown parameter; keep the grid usable and
          // stop asking for row ids instead of failing every page.
          rowIdsSupported.current = false;
          result = await fetchRows({
            path,
            start,
            count: BLOCK_SIZE,
            ...modeParam(query.where, filterMode),
            order: query.order || undefined,
          });
        }
        if (result.rowIds) {
          result.rowIds.forEach((id, offset) => rowIdsRef.current.set(start + offset, id));
        }
        // The first block tells us how tall the virtual sheet is.
        setTotal((current) => (current === 0 ? result.total : current));
        cacheRef.current.set(block, result.rows);
        setVersion((value) => value + 1);
      } catch (problem) {
        setState("error");
        setError(describeError(problem));
      } finally {
        pendingRef.current.delete(block);
      }
    },
    [path, query],
  );

  // A filtered result bigger than one download is a prefix, and the export line that says so
  // lives in the tools drawer — a reader who never opens it would ship truncated data. Say it
  // once per (sheet, filter) where it cannot be missed.
  const cappedWarned = useRef<string>("");
  useEffect(() => {
    const key = `${path}|${query.where}|${filterMode}`;
    if (matched === null || matched <= EXPORT_LIMIT || cappedWarned.current === key) return;
    cappedWarned.current = key;
    setNotice(
      `当前筛选有 ${matched.toLocaleString()} 行；单个文件最多 ${EXPORT_LIMIT.toLocaleString()} 行，全部数据可以用「分卷导出」逐卷拿到`,
    );
  }, [matched, path, query.where, filterMode]);

  const ensureBlocks = useCallback(
    (from: number, to: number) => {
      for (const block of blocksFor(from, to)) {
        if (!cacheRef.current.get(block) && !pendingRef.current.has(block)) {
          void loadBlock(block);
        }
      }
    },
    [loadBlock],
  );

  const refreshMeta = useCallback(async () => {
    setState("loading");
    setError({ message: "", hint: "" });
    try {
      const [schemaResult, journalResult, meta, sheetMeta] = await Promise.all([
        fetchSchema(path, delimParam),
        fetchJournal(path),
        fetchRows({ path, start: 0, count: 1, delim: delimParam }),
        fetchSheet(path).catch(() => null),
      ]);
      setSchema(schemaResult);
      const stored = readFrozen(path);
      setFrozenColumns(
        stored ?? sheetMeta?.frozenColumns ?? [],
      );
      // Frozen rows are a count, kept apart from the column list (and remembered per sheet).
      setFrozenRows(readFrozenRows(path));
      // 记住这次的 stamp：自己刷新过之后不该再报「别处改过」。
      knownStamp.current = sheetMeta?.stamp ?? knownStamp.current;
      knownSourceStamp.current = sheetMeta?.sourceStamp ?? knownSourceStamp.current;
      setChangedElsewhere(false);
      setChangedJournal(false);
      setChangedSource(false);
      setJournal(journalResult);
      // A filtered window reports the matched count itself, so a joined
      // `where=a|b` needs no second endpoint (and /filter only takes one clause).
      let size = meta.total;
      if (query.where) {
        const filtered = await fetchRows({
          path,
          start: 0,
          count: 1,
          ...modeParam(query.where, filterMode),
          order: query.order || undefined,
        });
        size = filtered.total;
        let exact = filtered.totalExact ?? true;
        // The window cache reports a lower bound once a result exceeds its prefix.
        // `/filter` knows the real matched count, so a pristine sheet asks it and
        // stops showing "≥" for an ordinary filter.
        if (!exact && !journalResult.count && filterMode === "all") {
          let counted: number | null = null;
          try {
            counted = (await filter(path, query.where, 1)).matched;
          } catch {
            counted = null;
          }
          const resolved = resolveTotal(filtered, counted);
          size = resolved.total;
          exact = resolved.exact;
        }
        setTotalExact(exact);
        setMatched(size);
      } else {
        setMatched(null);
        setTotalExact(true);
      }
      setTotal(size);
      setState("ready");
      ensureBlocks(0, Math.min(BLOCK_SIZE, size));
    } catch (problem) {
      setState("error");
      setError(describeError(problem));
    }
  }, [path, query, ensureBlocks]);

  // 「真的重读一遍」：缓存、待取块、行号映射、滚动位置一起复位，然后重新拉 meta 与首屏。
  // 焦点提示的「刷新看最新值」必须走这里——只调 refreshMeta 会刷新元数据、格子仍来自缓存
  // （12-16 实测：`/rows` 已经是 321，界面还显示 888）。
  const reloadSheet = useCallback(
    (keepPosition = false) => {
      cacheRef.current.clear();
      pendingRef.current.clear();
      rowIdsRef.current.clear();
      // 「重读这张表」不该顺带把读者弹回第一行（12-17 实测：点「再看一遍」是为了确认状态，
      // 结果视野被刷新了）。这里先记下滚动位置，数据回来后再恢复；表变短时浏览器自己会夹住。
      savedScroll.current = keepPosition ? (scrollRef.current?.scrollTop ?? null) : null;
      if (!keepPosition) setStart(0);
      void refreshMeta();
    },
    [refreshMeta],
  );

  useEffect(() => {
    // 换了视图（筛选/排序/换表）：行号不再是原来那批记录，**选择必须清掉**再重读。
    // 12-17 实测：选中第 2 行（berlin,20），按 city 排序后第 2 行变成 paris,10，高亮却跟着号码走了。
    if (selection !== null || selectedRows.size > 0 || pendingOps !== null || draft !== null) {
      setSelection(null);
      setFocus(null);
      setSelectedRows(new Set());
      setPendingOps(null);
      setDraft(null);
      setNotice(selectionClearedByViewChange());
    }
    reloadSheet();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, query]);

  useEffect(() => {
    // 只在「窗口重新获得焦点 / 标签页变回可见」时探一次；**没有定时器**。
    // 节流 5 秒的依据写在 `focusprobe.ts`：实测可见频率 1.41 s，5 秒把 12 次/分压到 3 次/分。
    const probe = () => {
      const now = Date.now();
      if (!shouldProbe(now, lastProbeAt.current)) return;
      lastProbeAt.current = now;
      void fetchSheet(path)
        .then((meta) => {
          const journalChanged = changedElsewhereDetected(knownStamp.current, meta.stamp);
          const sourceChanged = changedElsewhereDetected(knownSourceStamp.current, meta.sourceStamp);
          if (journalChanged || sourceChanged) {
            pendingStamp.current = meta.stamp ?? null;
            pendingSourceStamp.current = meta.sourceStamp ?? null;
            setChangedJournal(journalChanged);
            setChangedSource(sourceChanged);
            setChangedElsewhere(true);
          }
        })
        .catch(() => {
          // 探针失败不说话：它只是个提醒，不能影响正在用的界面。
        });
    };
    const onVisible = () => {
      if (document.visibilityState === "visible") probe();
    };
    window.addEventListener("focus", probe);
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      window.removeEventListener("focus", probe);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [path]);

  // One place computes what the tab should say; the strip only renders it.
  const tabMarkNow = tabMark({
    where: query.where,
    order: query.order,
    journalCount: journal?.count ?? 0,
    staged: pendingOps || draft !== null ? 1 : 0,
  });
  useEffect(() => {
    onMark?.(tabMarkNow);
    // The mark is derived from exactly these three things.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tabMarkNow.label, tabMarkNow.title]);

  const setStart = (next: number) => {
    // A row number is a pixel offset only while the sheet fits in the container; above the
    // cap the map owns that conversion, so every "jump to row" lands where it says.
    const top = compressed ? scrollTopForRow(next, total, rowHeight) : Math.max(0, next) * rowHeight;
    const node = scrollRef.current;
    if (node) node.scrollTop = top;
    // Read the box back: past the end the browser clamps, and a state that disagrees with
    // the scroll position paints a window the user is not looking at.
    setScrollTop(node ? node.scrollTop : top);
  };

  // Shift+wheel is a mouse user's only way to scroll sideways, and React's own wheel
  // listener is passive — `preventDefault` there is ignored and the page scrolls vertically
  // instead. A native listener with { passive: false } is the only way to own the gesture.
  useEffect(() => {
    const node = scrollRef.current;
    if (!node) return;
    const onWheel = (event: WheelEvent) => {
      const intent = wheelIntent(event);
      if (!wheelIsHorizontal(intent)) return;
      if (node.scrollWidth <= node.clientWidth) return;
      event.preventDefault();
      node.scrollLeft += intent.x;
    };
    node.addEventListener("wheel", onWheel, { passive: false });
    return () => node.removeEventListener("wheel", onWheel);
  }, []);

  // Measure the scrolling viewport so the visible row count follows the window.
  useEffect(() => {
    const node = scrollRef.current;
    if (!node) return;
    const measure = () => setViewport(node.clientHeight || 640);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);

  // The sticky header and the pinned rows sit inside the scroll box, so they are viewport
  // pixels that never show a scrolling row.
  const pinnedHeight = headerHeight + (frozenRows > 0 ? clampFrozenRows(frozenRows, total) * configuredHeight : 0);
  // Below the cap this is exactly `visibleRange`: same rows, same spacers, same numbers.
  // Above it the window is whatever row the compressed map puts under `scrollTop`.
  const range = useMemo(
    () =>
      compressed
        ? compressedRange(scrollTop, viewport, total, rowHeight, { pinned: pinnedHeight })
        : visibleRange(scrollTop, viewport, total, rowHeight),
    [compressed, scrollTop, viewport, total, rowHeight, pinnedHeight],
  );

  useEffect(() => {
    if (clauses.length === 0) {
      setClauseCounts({});
      return;
    }
    let alive = true;
    Promise.all(
      clauses.map((clause) =>
        filter(path, clause, 1)
          .then((result) => [clause, result.matched] as const)
          .catch(() => [clause, null] as const),
      ),
    ).then((pairs) => {
      if (alive) setClauseCounts(countsFromPairs(pairs));
    });
    return () => {
      alive = false;
    };
  }, [path, clauses]);

  const columns = useMemo(() => {
    if (schema?.columns?.length) {
      return schema.columns.map((column) => column.name);
    }
    return [];
  }, [schema]);

  useEffect(() => {
    setHidden(hiddenFor(loadHidden(), path));
    setOrder(loadOrder(path));
  }, [path]);

  const ordered = useMemo(() => applyOrder(columns, order), [columns, order]);
  const activeCell = useMemo(() => {
    if (!selection) return null;
    const block = cacheRef.current.get(Math.floor(selection.row / BLOCK_SIZE));
    const value = block?.[selection.row % BLOCK_SIZE]?.[selection.col];
    const column = columns[selection.col] ?? "";
    return cellStatus(selection.row, selection.col, value ?? "", kindOf(schema?.columns, column));
  }, [selection, columns, schema, version]);

  const activeShape = useMemo(() => rangeShape(selection, focus), [selection, focus]);

  const visible = useMemo(
    () => visibleColumns(ordered, hidden),
    [ordered, hidden],
  );

  // One decision for the focus ring: the cell when the box has focus and the cursor is
  // painted, the box when there is nothing to point at, nothing when the editor owns it.
  const gridFocus = focusIndicator({
    focused: gridFocusOwner === "grid",
    editing: draft !== null,
    selection,
    rendered: { from: range.from, to: range.to },
    columns: columns.length,
    scope,
  });
  const gridActiveCell = activeCellId({
    focused: gridFocusOwner === "grid",
    editing: draft !== null,
    selection,
    rendered: { from: range.from, to: range.to },
    columns: columns.length,
    scope,
  });

  const persistOrder = (next: string[]) => {
    setOrder(next);
    const map = loadOrderMap();
    map[path] = next;
    saveOrderMap(map);
  };

  const onDropColumn = (target: string) => {
    if (!dragColumn || dragColumn === target) return;
    persistOrder(moveColumn(ordered, dragColumn, target));
    setDragColumn(null);
  };

  const togglePinColumn = (name: string) => {
    setFrozenColumns(togglePin(visible, frozenColumns, name));
  };

  const changeNumbers = (next: NumberRule[]) => {
    setNumberRules(next);
    saveNumbers(path, next);
  };

  const shareView = async () => {
    const hash = shareHash({ path, where: query.where, order: query.order });
    try {
      globalThis.history?.replaceState(null, "", hash);
      await globalThis.navigator?.clipboard?.writeText(shareUrl(globalThis.location?.href ?? "", {
        path,
        where: query.where,
        order: query.order,
      }));
      setNotice(`已复制视图链接：${hash}`);
    } catch {
      setNotice(`可手抄这个链接：${hash}`);
    }
  };

  const toggleSheetLock = () => {
    const state = toggleLock(loadLocked(), path);
    saveLocked(state);
    setLocked(isLocked(state, path));
    setNotice(isLocked(state, path) ? "sheet locked: edits are refused" : "sheet unlocked");
  };

  const changeRules = (next: FormatRule[]) => {
    setRules(next);
    saveRules(path, next);
  };

  // The name manager needs the current rectangle: focus is one corner, the
  // selection is the other (or the same cell when nothing is dragged).
  const nameSelection = selection
    ? {
        name: "",
        at: "",
        startRow: Math.min(selection.row, focus?.row ?? selection.row),
        startCol: Math.min(selection.col, focus?.col ?? selection.col),
        endRow: Math.max(selection.row, focus?.row ?? selection.row),
        endCol: Math.max(selection.col, focus?.col ?? selection.col),
      }
    : null;

  const changeNames = (next: NameStore) => {
    setNameStore(next);
    saveNameStore(next);
  };

  const jumpToName = (range: { startRow: number; startCol: number; endRow: number; endCol: number; name: string }) => {
    setStart(range.startRow);
    setSelection({ row: range.startRow, col: range.startCol });
    setFocus({ row: range.endRow, col: range.endCol });
    setNotice(`已跳转到「${range.name}」`);
  };

  const toggleAutofit = () => {
    setAutofit((value) => !value);
  };

  const toggleDensity = () => {
    const next: Density = density === "comfortable" ? "compact" : "comfortable";
    setDensity(next);
    saveDensity(next);
  };

  const toggleKindVisibility = (kind: Kind) => {
    const next = toggleKind(schema?.columns, columns, hidden, kind);
    if (next === hidden) return;
    setHidden(next);
    saveHidden(setHiddenFor(loadHidden(), path, next));
  };

  useEffect(() => {
    if (!commitCell) return;
    const column = columns[commitCell.col];
    if (!column) return;
    const ops = setCellOps(commitCell.row, column, commitCell.value);
    if (!ops) {
      setSelection({ row: commitCell.row, col: commitCell.col });
      setDraft(null);
      setNotice(UNWRITABLE_VALUE);
      return;
    }
    setSelection({ row: commitCell.row, col: commitCell.col });
    setDraft(null);
    setBusy(true);
    setNotice("");
    previewEdit(path, ops)
      .then((result) => {
        setPreview(result);
        setPendingOps(ops);
      })
      .catch((problem: unknown) => {
        setPreview(null);
        setPendingOps(null);
        setNotice(formatError(problem), true);
      })
      .finally(() => setBusy(false));
    // The nonce changes on every submission, even for the same cell and value.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [commitCell?.nonce]);

  const toggleColumnVisibility = (name: string) => {
    const next = toggleVisible(columns, hidden, name);
    if (next === hidden) {
      setNotice("至少要保留一列可见");
      return;
    }
    setHidden(next);
    const map = setHiddenFor(loadHidden(), path, next);
    saveHidden(map);
  };

  const focusOnColumn = (name: string) => {
    const next = focusColumn(columns, name);
    setHidden(next);
    saveHidden(setHiddenFor(loadHidden(), path, next));
    setNotice(focusLabel(columns, name));
  };

  const restoreColumns = () => {
    setHidden([]);
    saveHidden(setHiddenFor(loadHidden(), path, []));
    setNotice(restoreLabel([]));
  };

  const barScales = useMemo(() => {
    if (!barsOn) return [];
    const sample = cacheRef.current.get(0) ?? [];
    const hidden = new Set(barHidden[path] ?? []);
    return scalesFrom(columns, sample).filter((scale) => !hidden.has(scale.column));
  }, [barsOn, columns, version, path, barHidden]);

  const baseWidths = useMemo(() => {
    const sample = cacheRef.current.get(0) ?? [];
    return columnWidths(columns, sample);
  }, [columns, version]);

  useEffect(() => {
    setManualWidths(storedWidths(loadWidths(), path));
    setManualHeight(loadHeights()[path] ?? null);
    setHistory(loadHistory()[path] ?? []);
    setAliases(loadAliases());
    setNamed(loadNamed());
    setNamedSelected("");
  }, [path]);

  useEffect(() => {
    let alive = true;
    setSampledColumns([]);
    fetchStats(path, 5_000)
      .then((result) => {
        if (alive) setSampledColumns(result.columns);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [path, version]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "h") {
        event.preventDefault();
        setReplaceOpen(true);
        return;
      }
      const action = resolveShortcut(event.key, event);
      if (!action) return;
      const target = event.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) {
        return;
      }
      event.preventDefault();
      if (action === "find-all") {
        if (hits.length === 0) setNotice("先搜索，再用查找全部");
        else setFindOpen(true);
      }
      if (action === "paste") {
        if (!selection) setNotice("请先选中一个单元格");
        else if (!canMutate(sheetLocked())) setNotice(blockedNotice());
        else setPasteOpen(true);
      }
      if (action === "freeze-rows") {
        const options = [0, 1, 2, 3, 5];
        const next = options[(options.indexOf(frozenRows) + 1) % options.length] ?? 0;
        setFrozenRows(next);
        setNotice(next === 0 ? "已取消冻结行" : `冻结 ${next} 行`);
      }
      if (action === "focus-column") {
        const name = selection ? ordered[selection.col] : undefined;
        if (!name) setNotice("请先选中一个单元格");
        else focusOnColumn(name);
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [hits, selection, locked, frozenRows, ordered, canMutate, blockedNotice]);

  const beginResize = (column: string, startX: number, startWidth: number) => {
    const onMove = (event: MouseEvent) => {
      const next = dragWidth(startWidth, event.clientX - startX);
      setManualWidths((current) => ({ ...current, [column]: next }));
      setResizeHint({ label: widthHint(column, next), x: event.clientX + 12, y: event.clientY - 28 });
    };
    const onUp = () => {
      document.removeEventListener("mousemove", onMove);
      document.removeEventListener("mouseup", onUp);
      setResizeHint(null);
      setManualWidths((current) => {
        const width = current[column];
        if (width === undefined) return current;
        // Bounded save: a user who opens hundreds of sheets should not grow this forever.
        saveWidthsBounded(setStoredWidth(loadWidths(), path, column, width));
        setNotice(commitHint({ column, width }));
        return current;
      });
    };
    document.addEventListener("mousemove", onMove);
    document.addEventListener("mouseup", onUp);
  };

  const fitColumn = async (column: string) => {
    try {
      const response = await fetchRows({
        path,
        start: range.from,
        count: AUTOFIT_SAMPLE,
        where: query.where || undefined,
        order: query.order || undefined,
        columns: column,
      });
      const width = autofitWidths([column], response.rows)[column];
      if (width === undefined) return;
      setManualWidths((current) => ({ ...current, [column]: width }));
      saveWidthsBounded({ ...loadWidths(), [path]: { ...storedWidths(loadWidths(), path), [column]: width } });
      setNotice(columnFitHint(column, width));
    } catch (problem) {
      setNotice(formatError(problem), true);
    }
  };

  const resetColumnWidth = (column: string) => {
    setManualWidths((current) => {
      const next = { ...current };
      delete next[column];
      return next;
    });
    saveWidthsBounded(clearStoredWidth(loadWidths(), path, column));
    setNotice(`${column}：已恢复自适应列宽`);
  };

  const beginRowResize = (startY: number) => {
    const start = rowHeight;
    const onMove = (event: MouseEvent) => {
      const next = dragRowHeight(start, event.clientY - startY);
      setManualHeight(next);
      setResizeHint({ label: heightHint(next), x: event.clientX + 12, y: event.clientY - 28 });
    };
    const onUp = () => {
      document.removeEventListener("mousemove", onMove);
      document.removeEventListener("mouseup", onUp);
      setResizeHint(null);
      setManualHeight((current) => {
        if (current === null) return current;
        saveHeights(setStoredHeight(loadHeights(), path, current));
        setNotice(heightCommitHint(current));
        return current;
      });
    };
    document.addEventListener("mousemove", onMove);
    document.addEventListener("mouseup", onUp);
  };

  const resetRowHeight = () => {
    const previous = manualHeight;
    setManualHeight(null);
    saveHeights(clearStoredHeight(loadHeights(), path));
    setNotice(heightResetNotice(previous));
  };

  useEffect(() => {
    const store = loadStore();
    if (query.where.trim() === "" && query.order.trim() === "") {
      // An empty view is not stored — but it must also *evict* the old one, otherwise
      // clearing a filter comes back on the next load and the grid reopens filtered.
      if (store[path]) saveViewStore(nextViewStore(store, path, query));
      return;
    }
    saveViewStore(nextViewStore(store, path, query));
    setHistory((current) => {
      const next = pushView(current, query);
      const map: HistoryMap = { ...loadHistory(), [path]: next };
      saveHistory(map);
      return next;
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, query.where, query.order, filterMode]);

  useEffect(() => {
    const view =
      initialQuery ??
      (() => {
        const remembered = viewFor(VIEW_STORE, path);
        return remembered && !isEmptyView(remembered) ? remembered : null;
      })();
    setQuery({ where: view?.where ?? "", order: view?.order ?? "" });
    setWhereDraft(view?.where ?? "");
    setOrderDraft(view?.order ?? "");
    setSort(view?.order ? sortFromOrder(view.order) : null);
    // Opening a sheet restores its remembered view; later edits save it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, initialQuery?.where, initialQuery?.order]);

  useEffect(() => {
    setRules(loadRules(path));
    setNumberRules(loadNumbers(path));
    setLocked(isLocked(loadLocked(), path));
  }, [path]);

  const widths = useMemo(() => {
    return columns.map((column, index) => {
      if (manualWidths[column] !== undefined) return manualWidths[column];
      if (!autofit) return baseWidths[index] ?? 80;
      return Math.max(baseWidths[index] ?? 80, widthMemory[column] ?? 0);
    });
  }, [columns, baseWidths, widthMemory, autofit, manualWidths]);

  // Measure the overflow once the grid has rendered: the first paint is also when the
  // user sees a cut-off table, so waiting for a scroll event would be too late.
  useEffect(() => {
    const node = scrollRef.current;
    if (!node) return;
    const edges = overflowEdges(node.scrollLeft, node.clientWidth, node.scrollWidth);
    setOverflow((current) =>
      current.left === edges.left && current.right === edges.right ? current : edges,
    );
  }, [columns, widths, viewport, total]);

  const rowNoWidth = useMemo(() => rowNumberWidth(total), [total]);

  // Cumulative lefts for every column: the body pins with these, and so must the header,
  // or the two disagree and a frozen cell slides out from under its own heading.
  const offsets = useMemo(() => leftOffsets(widths, rowNoWidth), [widths, rowNoWidth]);

  // Arithmetic cannot pin a sticky cell: the table's real layout (the row-number gutter, a
  // column that grew to fit its header) differs from our numbers, and a few pixels off is a
  // column that slides under the gutter as you scroll. Measure the rendered positions once
  // per layout instead, and keep the arithmetic only as the first-paint fallback.
  const [pinnedLefts, setPinnedLefts] = useState<Record<string, number>>({});
  useEffect(() => {
    const node = scrollRef.current;
    const header = node?.querySelector("thead tr");
    if (!(node instanceof HTMLElement) || !(header instanceof HTMLElement)) return;
    const box = node.getBoundingClientRect();
    const measured: Record<string, number> = {};
    for (const th of Array.from(header.children)) {
      if (!(th instanceof HTMLElement) || !th.classList.contains("frozen")) continue;
      const name = th.getAttribute("data-column");
      // Content coordinates: this is exactly what `position: sticky; left` is measured in.
      if (name) {
        measured[name] = Math.max(0, Math.round(th.getBoundingClientRect().left - box.left + node.scrollLeft));
      }
    }
    setPinnedLefts((current) => {
      const same =
        Object.keys(measured).length === Object.keys(current).length &&
        Object.entries(measured).every(([name, left]) => current[name] === left);
      return same ? current : measured;
    });
  }, [visible, frozenColumns, widths, total, density]);

  useEffect(() => {
    if (!autofit || columns.length === 0) return;
    const rows: (string | undefined)[][] = [];
    for (let row = range.from; row < range.to; row += 1) {
      const block = cacheRef.current.get(Math.floor(row / BLOCK_SIZE));
      const offset = row % BLOCK_SIZE;
      const cells = block?.[offset];
      if (cells) rows.push(cells);
    }
    if (rows.length === 0) return;
    const measured = windowWidths(columns, rows, baseWidths);
    const next = widen(widthMemory, columns, measured);
    if (grew(widthMemory, next)) setWidthMemory(next);
    // Measuring the visible window is the whole point of autofit.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [autofit, range.from, range.to, columns, baseWidths, version]);

  const frozen = useMemo(
    () => frozenLayout(visible, frozenColumns),
    [visible, frozenColumns],
  );

  const kinds = useMemo(() => {
    const map = new Map<string, string>();
    schema?.columns.forEach((column) => map.set(column.name, column.kind ?? ""));
    return map;
  }, [schema]);

  useEffect(() => {
    ensureBlocks(range.from, range.to);
  }, [range.from, range.to, ensureBlocks, version]);


  useEffect(() => {
    const node = headRef.current;
    if (!node) return;
    setHeaderHeight(Math.max(20, Math.round(node.getBoundingClientRect().height)));
  }, [version, frozenRows, columns.length, density]);

  const onScroll = useCallback((event: React.UIEvent<HTMLDivElement>) => {
    const began = performance.now();
    const node = event.currentTarget;
    setScrollTop(node.scrollTop);
    setRenderMs(Math.round(performance.now() - began));
  }, []);

  const cellText = (row: number, col: number): string => {
    const block = cacheRef.current.get(Math.floor(row / BLOCK_SIZE));
    const offset = row % BLOCK_SIZE;
    return block?.[offset]?.[col] ?? "";
  };

  const reportActive = (row: number, col: number, value?: string) => {
    onActive?.({
      row,
      col,
      column: columns[col] ?? "",
      value: value ?? cellText(row, col),
    });
  };

  const selectCell = (row: number, col: number, extend: boolean) => {
    if (extend && selection) {
      setFocus({ row, col });
      setDraft(null);
      setPreview(null);
      setPendingOps(null);
      return;
    }
    setSelection({ row, col });
    setFocus(null);
    reportActive(row, col);
  };

  const beginEdit = (row: number, col: number, current: string) => {
    if (!canMutate(sheetLocked())) {
      setNotice(blockedNotice());
      return;
    }
    const advice = editCoordinateAdvice({
      mapped: rowIdsRef.current.has(row),
      filtered: query.where.trim() !== "",
      ordered: query.order.trim() !== "",
    });
    if (advice) {
      // Offer the step that actually changes the answer, not just the reason.
      setNotice(advice.fix === "clear-filter" ? `${advice.message} ［清除筛选并排序］` : advice.message);
      setCoordinateFix(advice.fix);
      return;
    }
    setCoordinateFix(null);
    setSelection({ row, col });
    reportActive(row, col, current);
    setFocus(null);
    setDraft(current);
    setOriginal(current);
    setPreview(null);
    setPendingOps(null);
    setTimeout(() => inputRef.current?.focus(), 0);
  };

  const moveSelection = (key: string, shift: boolean, ctrl = false): boolean => {
    const move = moveFor(key, shift, ctrl);
    if (!move || !selection) return false;
    // One page is however many whole rows the viewport shows: PageDown must land on a
    // row the user can actually see, not a fixed guess.
    const pageRows = Math.max(1, Math.floor(viewport / rowHeight));
    const target = nextCell(
      { row: selection.row, col: selection.col },
      move,
      total,
      columns.length,
      pageRows,
    );
    if (tabExitsGrid(move, { row: selection.row, col: selection.col }, target)) {
      // At the last (or first) cell Tab cannot move the cursor. Swallowing it there
      // would trap the keyboard on the sheet, so the browser gets to move focus out.
      return false;
    }
    setSelection(target);
    setDraft(null);
    setPreview(null);
    setPendingOps(null);
    reportActive(target.row, target.col);
    // Keep the target cell inside the rendered window, both ways: a cursor that moves
    // off to the right must bring its column along, or the user types into a cell they
    // cannot see.
    const node = scrollRef.current;
    if (node) {
      // The sticky header sits inside the scroll box, so the room actually available
      // for rows is the box minus the header. Ignoring it left the last row clipped.
      const headHeight = headRef.current?.offsetHeight ?? 0;
      const room = Math.max(1, node.clientHeight - headHeight);
      // Borders make the real row shorter than the configured height (24.5 vs 25), and
      // over a few hundred rows that drift hides the target. Measure one row and use it.
      const firstRow = node.querySelector(".grid tbody tr:not(.spacer)");
      const measured = firstRow instanceof HTMLElement ? firstRow.getBoundingClientRect().height : 0;
      // Compressed: a row is a fraction of a pixel of the shared scroll space, so the map's
      // step replaces the measured row height — same three rules, same "only when needed".
      const step = compressed ? scrollStep(total, rowHeight) : measured > 0 ? measured : rowHeight;
      const top = target.row * step;
      if (target.row >= total - 1) {
        // The last row is the one place where the browser's own clamp is exact.
        node.scrollTop = node.scrollHeight;
      } else if (top < node.scrollTop) node.scrollTop = top;
      else if (top + step > node.scrollTop + room) {
        node.scrollTop = top + step - room;
      }
      const head = headRef.current;
      if (head) {
        // +1 for the row-number column, which is rendered first.
        const th = head.querySelectorAll("th")[target.col + 1];
        if (th instanceof HTMLElement) {
          node.scrollLeft = nextScrollLeft(
            node.scrollLeft,
            node.clientWidth,
            th.offsetLeft,
            th.offsetWidth,
          );
        }
      }
    }
    return true;
  };

  const stageEdit = async () => {
    if (!selection || draft === null) return;
    if (!canMutate(sheetLocked())) {
      setNotice(blockedNotice());
      return;
    }
    const ops = setCellOps(fileRow(selection.row), columns[selection.col] ?? "", draft);
    if (!ops) {
      setNotice(UNWRITABLE_VALUE);
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      setPreview(await previewEdit(path, ops));
      setPendingOps(ops);
      const warnings = warningsFor(draft, cellRules, columns[selection.col] ?? "");
      if (warnings.length > 0) {
        setNotice(`校验提示：${warnings.join("；")}（仍可确认写入）`);
      } else {
        // 不吭声会被读成「已经保存了」：明说这是暂存，以及怎么应用。
        setNotice(stagedNotice(columns[selection.col] ?? "", draft ?? ""));
      }
    } catch (problem) {
      setPreview(null);
      setPendingOps(null);
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  // What the last write did, so 撤销 can name it instead of saying "一步".
  const lastWriteRef = useRef<Receipt | null>(null);
  const closeColumnMenu = () => {
    setColumnMenu(null);
    setConfirmDropColumn(null);
  };

  // 右键菜单只在按下时打开；Esc / 点别处关掉，和单元格右键菜单同一套手感。
  useEffect(() => {
    if (!columnMenu) return;
    const close = () => closeColumnMenu();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", onKey);
    };
  }, [columnMenu]);

  const commitColumnRename = async () => {
    const from = renamingColumn;
    const to = renameDraft.trim();
    if (!from) return;
    if (to === "" || to === from) {
      setRenamingColumn(null);
      return;
    }
    if (columns.includes(to)) {
      setNotice(`「${to}」已经是表里另一个列名；换一个名字再改。`);
      return;
    }
    try {
      await renameColumn(path, from, to);
      setRenamingColumn(null);
      setNotice(`已把「${from}」改名为「${to}」——可撤销；撤销后列名恢复。`);
      await reloadSheet(true);
    } catch (problem) {
      setNotice(`改列名失败：${formatError(problem)}`, true);
    }
  };

  const dropOneColumn = async (name: string) => {
    try {
      await dropColumn(path, name);
      closeColumnMenu();
      setNotice(
        `已从整张表移除「${name}」——可撤销；撤销后列和数据都回来。`,
      );
      await reloadSheet(true);
    } catch (problem) {
      setNotice(`删列失败：${formatError(problem)}`, true);
    }
  };

  const afterWrite = async (
    message: string,
    subject: UndoSubject | null = null,
    receipt: Receipt | null = null,
    skipActivity = false,
  ) => {
    lastWriteRef.current = receipt;
    // The activity list repeats the same facts, phrased for reading rather than for a
    // toolbar: one write must not say different numbers in two places.
    if (!skipActivity) noteActivity("edit", receipt ? receipt.activity : message);
    setNoticeUndo(subject);
    cacheRef.current.clear();
    pendingRef.current.clear();
    rowIdsRef.current.clear();
    setPreview(null);
    setPendingOps(null);
    setPendingRange(null);
    setDraft(null);
    setSelection(null);
    setFocus(null);
    setNotice(subject ? undoNotice(subject, message) : message);
    await refreshMeta();
  };

  const confirmEdit = async () => {
    if (!pendingOps || !selection) return;
    setBusy(true);
    setNotice("");
    try {
      await setCellWithExpect({
        path,
        row: fileRow(selection.row),
        column: columns[selection.col] ?? "",
        value: draft ?? "",
        expect: original,
      });
      setEditHistory((current) =>
        pushEdit(current, {
          address: cellAddress(selection.row, selection.col),
          text: draft ?? "",
          at: new Date().toLocaleTimeString("zh-CN", { hour12: false }),
        }),
      );
      const warnings = warningsFor(draft ?? "", cellRules, columns[selection.col] ?? "");
      // The edit is journalled, so the notice can offer the same one-click undo every other write
      // does — and the sentence should say what changed, not claim it matches what was opened
      // (that phrasing belongs to the no-op case, which never reaches here).
      await afterWrite(
        warnings.length > 0
          ? `已写入 1 格：${columns[selection.col] ?? ""} → ${draft ?? ""}；校验提示：${warnings.join("；")}`
          : `已写入 1 格：${columns[selection.col] ?? ""} → ${draft ?? ""}`,
        "edit-cell",
      );
    } catch (problem) {
      // Two spellings of the same situation: our own "reload" sentinel, and the backend's 409 body.
      const stale = formatError(problem);
      if (stale.includes("reload") || /被改过了|value changed/i.test(stale)) {
        await afterWrite("这个单元格在你打开后已被改过——没有写入，已重新加载");
      } else {
        setNotice(formatError(problem), true);
      }
    } finally {
      setBusy(false);
    }
  };

  const prewarmCache = async () => {
    setBusy(true);
    setNotice("正在预热列式缓存…");
    try {
      const started = await startParquet(path);
      let status = await fetchJob(started.job);
      while (!isFinished(status)) {
        setNotice(jobLine(status));
        await new Promise((resolve) => setTimeout(resolve, 600));
        status = await fetchJob(started.job);
      }
      setNotice(jobLine(status));
      if (warmed(status)) setNotice("缓存已预热——排序与筛选的深页会直接定位索引");
      else if (!isFinished(status) || status.state === "failed") {
        // The job stopped; offering the same request again is one click, not a redone dialog.
        setNotice(`${jobLine(status)}——可以重试`, true, () => void prewarmCache());
      }
    } catch (problem) {
      setNotice(formatError(problem), true, () => void prewarmCache());
    } finally {
      setBusy(false);
    }
  };

  const PREVIEW_LIMIT = 100;

  const showExportPreview = async () => {
    setBusy(true);
    setNotice("");
    try {
      const rows = await exportPreview(path, {
        ...modeParam(query.where, filterMode),
        limit: PREVIEW_LIMIT,
      });
      setExportRows(rows);
    } catch (problem) {
      setExportRows(null);
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const inspectCell = async (row: number, col: number) => {
    const column = columns[col];
    if (!column) return;
    setBusy(true);
    setNotice("");
    try {
      setDetail(await cell(path, row + 1, column));
    } catch (problem) {
      setDetail(null);
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };


  /**
   * Delivers the remaining volumes one after another. Browsers throttle a burst of
   * downloads, so each volume is a separate click on a hidden link with a short gap; a
   * failure only marks that volume, and the done list is never cleared.
   */
  const [zipRunning, setZipRunning] = useState(false);
  // How many volumes the running pack will contain, so the progress line can say it.
  const [zipParts, setZipParts] = useState(0);
  const [zipProgress, setZipProgress] = useState<{ received: number; total: number | null } | null>(null);
  // One handle per run: cancelling is the only way out of a 300 MB download started by
  // accident, and a stale handle would abort the wrong request.
  const zipAbort = useRef<AbortController | null>(null);
  // What we already have on disk. Kept across attempts so "取消" is a pause, not a loss:
  // the archive endpoint answers Range, so the retry asks only for the missing tail.
  const zipPartial = useRef<{ chunks: Uint8Array[]; received: number; total: number | null } | null>(null);
  // Why the last attempt could not be finished and stitched, when it was not a plain cancel.
  const [zipFailure, setZipFailure] = useState<string | null>(null);

  /** Every volume as one archive: the server streams it, so this is a single request. */
  const deliverZip = async (resume = false) => {
    // Ask before spending: a filtered, picked-column, non-CSV or transcoded pack can only
    // come back 400, so it must not become a request at all (the button is disabled too).
    if (zipBlocked) {
      zipPartial.current = null;
      setZipFailure(zipBlocked);
      setNotice(zipBlocked);
      return;
    }
    const rows = matched && matched > 0 ? matched : total;
    const parts = exportParts(rows, partsLimit);
    if (parts.length === 0) return;
    const carried = resume ? zipPartial.current : null;
    if (!resume) zipPartial.current = null;
    setZipFailure(null);
    const controller = new AbortController();
    zipAbort.current = controller;
    setZipRunning(true);
    setZipParts(parts.length);
    const startAt = carried ? carried.received : 0;
    setZipProgress({ received: startAt, total: carried?.total ?? null });
    try {
      const header = carried ? rangeHeader({ received: carried.received, total: carried.total }) : null;
      const response = await fetch(
        zipExportUrl(exportScope, parts.length, partsLimit),
        { signal: controller.signal, headers: header ? { Range: header } : undefined },
      );
      if (!response.ok && response.status !== 206) {
        // A filtered or transcoded pack is refused with a 400 and a reason; "HTTP 400"
        // taught the user nothing, so the status becomes the sentence it stands for.
        throw new Error(zipFailureText(response.status, await zipRefusalDetail(response)));
      }
      const total = Number(response.headers.get("content-length")) || carried?.total || null;
      const offset = carried ? resumeOffset(response.status, carried.received) : 0;
      // A 200 in answer to a Range means the bytes we kept do not belong to this file:
      // start over rather than stitch two archives together.
      const chunks: Uint8Array[] = offset > 0 ? [...(carried?.chunks ?? [])] : [];
      let received = offset;
      // Publish the buffer as we fill it: a cancel in the middle must keep what arrived.
      zipPartial.current = { chunks, received, total: carried?.total ?? null };
      const absoluteTotal = response.status === 206 && total !== null ? offset + total : total;
      setZipProgress({ received, total: absoluteTotal });
      const reader = response.body?.getReader();
      if (reader) {
        for (;;) {
          const { done, value } = await reader.read();
          if (done) break;
          if (value) {
            chunks.push(value);
            received += value.byteLength;
            if (zipPartial.current) {
              zipPartial.current.received = received;
              zipPartial.current.total = absoluteTotal;
            }
            setZipProgress({ received, total: absoluteTotal });
          }
        }
      }
      // A resumed archive is two server generations stitched together: prove it is whole
      // before handing the user a file that only looks fine.
      if (received > 0 && carried) {
        const merged = new Uint8Array(received);
        let at = 0;
        for (const chunk of chunks) {
          merged.set(chunk, at);
          at += chunk.byteLength;
        }
        const problem = await verifyZip(merged);
        if (problem) {
          zipPartial.current = null;
          setZipFailure(resumeFailureText(problem));
          throw new Error(resumeFailureText(problem));
        }
      }
      const blob = new Blob(chunks as BlobPart[], { type: "application/zip" });
      const href = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      anchor.href = href;
      // The endpoint names the archive (`{stem}-{N}卷.zip`, Chinese names percent-encoded);
      // only fall back to the identical local rule when an older server sends no name.
      anchor.download = normaliseDownloadName(
        filenameFromDisposition(response.headers.get("content-disposition")) ??
          zipExportName(path, parts.length),
        "zip",
      );
      document.body.appendChild(anchor);
      anchor.click();
      document.body.removeChild(anchor);
      // The blob is big: releasing it keeps a second export from doubling the memory.
      window.setTimeout(() => URL.revokeObjectURL(href), 10_000);
      zipPartial.current = null;
      setZipProgress({ received: received || blob.size, total: absoluteTotal ?? blob.size });
      // An archive is built, not copied: the volumes inside are re-packed, so it owes
      // the same "not the source bytes" sentence as every other generated file.
      setNotice(
        exportNotice(
          `已打包 ${parts.length} 卷，正在下载 ${anchor.download}`,
          exportByteNote({ edits: journal?.count ?? 0, generated: "分卷 ZIP" }),
        ),
      );
    } catch (problem) {
      const cancelled = problem instanceof DOMException && problem.name === "AbortError";
      // Keep what arrived: a second click continues from here instead of re-downloading.
      const kept = zipPartial.current;
      if (kept && kept.received <= 0) zipPartial.current = null;
      const message = cancelled
        ? kept && kept.received > 0
          ? `已取消打包，已保留 ${formatBytes(kept.received)}，可继续`
          : "已取消打包"
        : problem instanceof Error
          ? problem.message
          : String(problem);
      // A refusal is not a cancellation: the pack can be asked for again with the same volumes,
      // and after a resume the kept bytes are already accounted for. Offering 重试 here is the
      // same contract the single-file export keeps.
      setNotice(message, !cancelled, cancelled ? null : () => void deliverZip(true));
    } finally {
      zipAbort.current = null;
      setZipRunning(false);
    }
  };

  const deliverParts = async (from: number) => {
    const rows = matched && matched > 0 ? matched : total;
    const parts = exportParts(rows, partsLimit);
    const columnsParam = partsColumnsParam(partsColumns ?? columns, columns);
    const queue = pendingParts(parts, batch).filter((part) => part.index >= from);
    if (queue.length === 0) return;
    setBatchRunning(true);
    for (const part of queue) {
      const url = filteredExportUrl(
        exportScope,
        partsFormat,
        columnsParam,
        // The volume size, not this volume's row count: a short last volume (say 120,000
        // rows of a 200,000-row window) is not one of the sizes the cap list knows, so
        // normalising it fell back to 100,000 and quietly cut the tail off the file.
        partsLimit,
        partsEncoding === "utf-8" ? undefined : partsEncoding,
        part.start,
      );
      const name = partFileName(
        path,
        partsFormat,
        part.index,
        partsEncoding === "utf-8" ? undefined : partsEncoding,
      );
      try {
        // One request per volume, so a failure is attributable to that volume.
        const response = await fetch(url);
        if (!response.ok) {
          // The status number is not the reader's problem: say the server gave no reason,
          // and keep two exits — retry this volume, or export the whole sheet once.
          throw new Error(
            "下载这一卷失败：服务端没有给出可读原因；可以重试这一卷，或改用一次导出整表",
          );
        }
        const blob = await response.blob();
        const href = URL.createObjectURL(blob);
        const anchor = document.createElement("a");
        anchor.href = href;
        anchor.download = name;
        document.body.appendChild(anchor);
        anchor.click();
        anchor.remove();
        URL.revokeObjectURL(href);
        setBatch((current) => recordPartDone(current, part));
      } catch (problem) {
        setBatch((current) => recordPartFailed(current, part, formatError(problem)));
      }
      await new Promise((resolve) => setTimeout(resolve, 250));
    }
    setBatchRunning(false);
  };

  const runHistory = async (direction: "undo" | "redo") => {
    if (!canMutate(sheetLocked())) {
      setNotice(blockedNotice());
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      const result = direction === "undo" ? await undo(path) : await redo(path);
      if (direction === "undo") {
        // The row stays in the list, struck as withdrawn: undo is history, not erasure.
        const taken = lastWriteRef.current;
        lastWriteRef.current = null;
        const line = taken
          ? `已撤销：${taken.activity} · 日志剩 ${result.applied ?? 0} 条`
          : `已撤销上一步 · 日志剩 ${result.applied ?? 0} 条`;
        // Mark first, then record on top of the marked list — recording against the old
        // array would drop the 已撤回 mark.
        const marked = recordActivity(markWithdrawn(activity, Date.now()), {
          kind: "edit",
          detail: line,
          at: Date.now(),
        });
        saveActivity(marked);
        setActivity(marked);
        await afterWrite(line, null, null, true);
        setNoticeUndo(null);
        return;
      }
      await afterWrite(`已重做 · 日志剩 ${result.applied ?? 0} 条`);
    } catch (problem) {
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const goToHit = (target: number | null) => {
    if (target === null) return;
    setSearchHit(target);
    setStart(target);
    setSelection({ row: target, col: 0 });
    setNotice(`命中第 ${target + 1} 行`);
  };

  const runSearch = async () => {
    const term = searchTerm.trim();
    if (!term) return;
    setFindOpen(false);
    setBusy(true);
    setNotice("");
    try {
      const result = await fetchSearch({ path, q: term, limit: 5_000 });
      setHits(hitIndexes(result.rows));
      setHitsTruncated(result.truncated);
      if (result.matched === 0) {
        setSearchHit(null);
        setNotice(`没搜到「${term}」（已扫描 ${result.scanned} 行）`);
      } else {
        const first = result.rows[0] - 1;
        setSearchHit(first);
        setNotice(
          `search "${term}": ${result.matched} match(es)${result.truncated ? " (truncated)" : ""}`,
        );
        setStart(first);
        setSelection({ row: first, col: 0 });
      }
    } catch (problem) {
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const toggleSort = (column: string) => {
    const next = nextSort(sort, column);
    setSort(next);
    const order = orderFor(next);
    setOrderDraft(order);
    setQuery({ where: query.where, order });
    noteActivity("sort", order ? `排序 ${order}` : `取消排序 ${column}`, undefined, {
      where: query.where,
      order,
    });
  };

  const applyQuery = () => {
    // Manual where wins and clears the chip filters: one source of truth.
    setClauses([]);
    const where = whereDraft.trim();
    noteActivity("filter", where ? `筛选 ${where}` : "清除筛选", undefined, {
      where,
      order: orderDraft.trim(),
    });
    setQuery({ where, order: orderDraft.trim() });
    setSort(sortFromOrder(orderDraft));
  };

  const exportFilterCsv = () => {
    const blob = new Blob([buildFilterCsv(clauses, filterMode)], { type: "text/csv;charset=utf-8" });
    const href = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = href;
    anchor.download = exportName("csv", clauses.length);
    anchor.click();
    setTimeout(() => URL.revokeObjectURL(href), 1000);
    setNotice(`已导出 ${clauses.length} 条筛选`);
  };

  const applyClauses = (next: string[]) => {
    setClauses(next);
    const where = joinClauses(next);
    const order = orderDraft.trim();
    setWhereDraft(where);
    setQuery({ where, order });
    // Record here, not in each caller: every way of building a filter ends at this line.
    noteActivity("filter", where ? `筛选 ${where}` : "清除筛选", undefined, { where, order });
  };

  const addColumnFilter = () => {
    const clause = buildClause(filterColumn, filterOp, filterValue);
    if (!clause) {
      setNotice("这个筛选需要列和值（或用「为空/不为空」操作）");
      return;
    }
    if (clauses.includes(clause)) {
      setNotice("这个筛选已经在用了");
      return;
    }
    applyClauses([...clauses, clause]);
    setFilterValue("");
  };
  // Clearing the condition must clear the clauses and the draft with it. Rows reloaded
  // without it, but the panel still listed the old clauses: one click away from a table
  // that looked empty for a reason nobody could see.
  const clearWhere = () => {
    setClauses([]);
    setWhereDraft("");
    setQuery((current) => ({ ...current, where: "" }));
    noteActivity("filter", "清除筛选");
  };

  const clearQuery = () => {
    setClauses([]);
    setWhereDraft("");
    setOrderDraft("");
    setSearchTerm("");
    setSearchHit(null);
    setQuery({ where: "", order: "" });
  };

  const inRange = (row: number, col: number) => {
    if (!selection || !focus) return false;
    const top = Math.min(selection.row, focus.row);
    const bottom = Math.max(selection.row, focus.row);
    const left = Math.min(selection.col, focus.col);
    const right = Math.max(selection.col, focus.col);
    return row >= top && row <= bottom && col >= left && col <= right;
  };

  const jumpToRow = (input: string) => {
    const target = parseJump(input, total, columns.length);
    if (!target) {
      setNotice(`请输入 1 到 ${total || "?"} 之间的行号，或像 A42 这样的单元格`);
      return;
    }
    setJumpRow(target.row);
    const node = scrollRef.current;
    if (node) {
      // Compressed sheets have no pixel offset per row; the map answers "where is row N".
      const top = compressed ? scrollTopForRow(target.row, total, rowHeight) : target.row * rowHeight;
      node.scrollTop = Math.max(0, top - node.clientHeight / 3);
    }
    void ensureBlocks(target.row, target.row + 1);
    if (target.col !== null) setSelection({ row: target.row, col: target.col });
    setJumpHistory((current) => pushJump(current, target.row, `第 ${target.shown} 行`));
    setNotice(`已跳到第 ${target.shown.toLocaleString()} 行`);
  };

  const runRowOp = async (ops: string, label: string, subject: UndoSubject | null = null) => {
    if (!canMutate(sheetLocked())) {
      setNotice(blockedNotice());
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      const preview = await previewEdit(path, ops);
      const result = await applyTransaction(path, ops);
      const receipt = writeReceipt({
        label,
        rowsBefore: preview.rows,
        rowsAfter: preview.rowsAfter,
        // `applied` from the backend is the journal's total after the write, not this
        // batch; the batch is what the ops string asked for.
        applied: ops.split(";").filter((part) => part !== "").length,
        journalCount: result.applied ?? 0,
      });
      await afterWrite(receipt.notice, subject, receipt);
    } catch (problem) {
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  // A click sets `selection` and clears `focus`, so gating the whole bar on both made it
  // unreachable in the real page: the batch-fill entry point never appeared. One selected
  // cell is a range of one, and it is the honest thing to offer there.
  const rangeAnchor = selection ?? null;
  const rangeEnd = focus ?? selection;
  const rangeCells = rangeAnchor && rangeEnd ? cellsInRange(rangeAnchor, rangeEnd) : [];
  const rangeSize = rangeAnchor && rangeEnd ? cellCount(rangeAnchor, rangeEnd) : 0;

  const loadTop = async () => {
    if (!topColumn) {
      setNotice("先选一列来查看");
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      const profile = await fetchAnalyze(path, 100);
      const column = profile.columns.find((entry) => entry.name === topColumn);
      if (!column) {
        setNotice(`这一列还没有统计画像：${topColumn}`);
        return;
      }
      setTopList(topValues(column.top));
      setTopSampled(column.rows);
      setNotice(`${topColumn}: ${column.distinct} distinct value(s)`);
    } catch (problem) {
      setTopList([]);
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const fillMatched = async () => {
    if (!canMutate(sheetLocked())) {
      setNotice(blockedNotice());
      return;
    }
    const term = searchTerm.trim();
    if (!term || !replaceColumn) {
      setNotice("先搜索内容并选一列");
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      const hits = await fetchSearch({
        path,
        q: term,
        columns: columns.join(","),
        limit: MAX_REPLACE_ROWS,
      });
      if (hits.rows.length === 0) {
        setNotice("没有匹配到任何行");
        return;
      }
      const ops = replaceOps(hits.rows, replaceColumn, replaceValue);
      if (ops === null) {
        setNotice("这个值含有分号（;），事务格式无法表达");
        return;
      }
      setPreview(await previewEdit(path, ops));
      setPendingRange({ ops });
    } catch (problem) {
      setPreview(null);
      setPendingRange(null);
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const previewRange = async () => {
    // The bar shows for a plain selection now, so this guard must not still demand a focus:
    // with one cell selected the button was visible and did nothing at all.
    if (!selection || rangeCells.length === 0) return;
    const ops = rangeOps(rangeCells, columns, rangeValue);
    if (!ops) {
      // Two different refusals: nothing to write into, and a value the grammar cannot carry.
      setNotice(
        rangeValue.includes(";") || /[\r\n]/.test(rangeValue)
          ? "这个值含有分号或换行，事务格式无法表达：拆成两次写入，或先把分号去掉"
          : "这个选区里没有可写的单元格",
      );
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      setPreview(await previewEdit(path, ops));
      setPendingRange({ ops });
    } catch (problem) {
      setPreview(null);
      setPendingRange(null);
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const exportName = (ext: string, rows?: number): string => {
    const now = new Date();
    const date = now.toISOString().slice(0, 10);
    const time = now.toTimeString().slice(0, 8);
    return resolveTemplate(nameTemplate, { sheet: sheetStem(path), date, time, rows, ext });
  };

  const autofitVisible = async () => {
    if (visible.length === 0) return;
    setBusy(true);
    try {
      const response = await fetchRows({
        path,
        start: range.from,
        count: Math.min(AUTOFIT_SAMPLE, Math.max(1, range.to - range.from)),
        where: query.where || undefined,
        order: query.order || undefined,
        columns: visible.join(","),
      });
      const widths = autofitWidths(visible, response.rows);
      const merged = { ...storedWidths(loadWidths(), path), ...widths };
      setManualWidths(merged);
      saveWidthsBounded({ ...loadWidths(), [path]: merged });
      setNotice(autofitSummary(Object.keys(widths).length));
    } catch (problem) {
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const exportSelectedRows = async () => {
    const rows = selectedSorted(selectedRows);
    if (rows.length === 0) {
      setNotice(selectionSummary(selectedRows));
      return;
    }
    setBusy(true);
    try {
      const start = rows[0];
      const count = rows[rows.length - 1] - start + 1;
      const response = await fetchRows({
        path,
        start,
        count,
        where: query.where || undefined,
        order: query.order || undefined,
        columns: visible.join(",") || undefined,
      });
      const picked = exportSelectionRows(selectedRows, start, response.rows);
      const blob = new Blob([buildSelectionCsv(response.columns, picked)], { type: "text/csv;charset=utf-8" });
      const href = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      anchor.href = href;
      anchor.download = exportName("csv", picked.length);
      anchor.click();
      setTimeout(() => URL.revokeObjectURL(href), 1000);
      setNotice(`已导出 ${picked.length} 行（选中 ${rows.length} 行）`);
    } catch (problem) {
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  const copyWindowMarkdown = async () => {
    setBusy(true);
    try {
      const response = await fetchRows({
        path,
        start: range.from,
        count: Math.max(1, range.to - range.from),
        where: query.where || undefined,
        order: query.order || undefined,
        columns: visible.join(",") || undefined,
      });
      const text = markdownTable(response.columns, response.rows);
      await navigator.clipboard?.writeText(text);
      setNotice(markdownSummary(response.rows.length, response.columns.length));
    } catch (problem) {
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  /** One row as tab-separated text, straight from the loaded block. */
  const selectionRowText = (row: number): string => {
    const block = cacheRef.current.get(Math.floor(row / BLOCK_SIZE));
    const data = block?.[row % BLOCK_SIZE] ?? [];
    return columns.map((_, index) => data[index] ?? "").join("\t");
  };

  const copyText = async (text: string, done: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setNotice(done);
    } catch {
      setNotice("这个浏览器不允许写剪贴板");
    }
  };

  const copySelection = async () => {
    if (!selection || !focus) return;
    const bounds = {
      top: Math.min(selection.row, focus.row),
      bottom: Math.max(selection.row, focus.row),
      left: Math.min(selection.col, focus.col),
      right: Math.max(selection.col, focus.col),
    };
    const columnNames = columns.slice(bounds.left, bounds.right + 1);
    const rows: (string | undefined)[][] = [];
    for (let row = bounds.top; row <= bounds.bottom; row += 1) {
      const blockRows = cacheRef.current.get(Math.floor(row / BLOCK_SIZE));
      const data = blockRows?.[row % BLOCK_SIZE] ?? [];
      rows.push(data.slice(bounds.left, bounds.right + 1));
    }
    const tsv = selectionTsv(columnNames, rows);
    try {
      await navigator.clipboard.writeText(tsv);
      const entry = { rows: rows.length, cols: columnNames.length };
      setCopyHistory((current) => pushCopy(current, entry));
      setNotice(copySummary(entry, copyCount(copyHistory) + 1));
    } catch {
      setNotice("当前浏览器环境不支持剪贴板——请用 Ctrl/Cmd+C，或手动选中再复制");
    }
  };

  const applyRange = async () => {
    if (!pendingRange) return;
    if (!canMutate(sheetLocked())) {
      setNotice(blockedNotice());
      return;
    }
    setBusy(true);
    setNotice("");
    try {
      const result = await applyTransaction(path, pendingRange.ops);
      setPendingRange(null);
      // This write is journalled, so the notice can offer the same 撤销 the single-cell
      // path offers; and the sentence is what the user reads, not a log line.
      await afterWrite(`已把 ${result.applied ?? 0} 个单元格作为一笔写入`, "paste");
    } catch (problem) {
      setNotice(formatError(problem), true);
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (!commands) return;
    commands.current = {
      "filter-clause": (clause?: string) => {
        if (clause) void applyClauses([...clauses, clause]);
      },
      "sort-clause": (order?: string) => {
        if (!order) return;
        setOrderDraft(order);
        setQuery({ where: joinClauses(clauses), order });
      },
      undo: () => void runHistory("undo"),
      redo: () => void runHistory("redo"),
      tools: () => setToolsOpen((value) => !value),
      "clear-activity": () => {
        const now = Date.now();
        if (clearArmed(clearAskedAt.current, now)) {
          clearAskedAt.current = null;
          saveActivity([]);
          setActivity([]);
          setExportDone(null);
          setNotice("操作记录已清空（表格数据没有动）");
          return;
        }
        clearAskedAt.current = now;
        setNotice(clearPrompt(activity.length));
      },
      "row-first": () => setStart(0),
      "row-last": () => setStart(Math.max(0, total - Math.floor(viewport / rowHeight))),
      "export-columns": () => setExportOpen(true),
      // The menu/quick-bar exports must carry the filter on screen, exactly like the
      // footer links do — otherwise "导出 CSV" silently writes the whole sheet. All
      // four formats go through one path so the empty-view guard cannot be forgotten.
      "export-csv": () => runExport("csv"),
      "export-tsv": () => runExport("tsv"),
      // Chinese Excel reads GBK as "ANSI"; UTF-8 shows garbled text there.
      "export-csv-gbk": () => runExport("csv", "gbk"),
      "export-xlsx": () => runExport("xlsx"),
      "export-json": () => runExport("json"),
      "export-ndjson": () => runExport("ndjson"),
      "insert-row-above": () => {
        if (selection) void runRowOp(insertAboveOp(selection.row), rowOpsLabel("above", selection.row), "insert-row");
      },
      "insert-row-below": () => {
        if (selection) void runRowOp(insertBelowOp(selection.row), rowOpsLabel("below", selection.row), "insert-row");
      },
      "delete-row": () => {
        if (selection) void runRowOp(deleteRowOp(selection.row), rowOpsLabel("delete", selection.row));
      },
      "edit-cell": () => {
        if (!selection) {
          setNotice("先选中一个单元格，再编辑");
          return;
        }
        beginEdit(selection.row, selection.col, cellText(selection.row, selection.col));
      },
      "inspect-cell": () => {
        // Both of these need a cell; without one they used to do nothing at all, which reads
        // as a broken menu rather than a missing step.
        if (!selection) {
          setNotice("先选中一个单元格，再看详情");
          return;
        }
        void inspectCell(selection.row, selection.col);
      },
      copy: () => void copySelection(),
      filter: () => setFilterDialog(columns[0] ?? ""),
      sort: () => setSortOpen(true),
      pivot: () => setPivotOpen(true),
      density: () => toggleDensity(),
      format: () => setFormatOpen(true),
      "rule-manager": () => setRuleManagerOpen(true),
      "name-manager": () => setNameManagerOpen(true),
      "style-preset": () => setPresetOpen(true),
      "page-setup": () => setPageOpen(true),
      "freeze-pane": () => setFreezePaneOpen(true),
      "range-filter": () => setRangeOpen(true),
      "number-format": () => setNumberOpen(true),
      "lock-toggle": () => toggleSheetLock(),
      databars: () => setBarsOn((current) => !current),
      convert: () => setConvertOpen(true),
      "share-view": () => void shareView(),
      paste: () => {
        if (!selection) {
          setNotice("请先选中一个单元格");
          return;
        }
        if (!canMutate(sheetLocked())) {
          setNotice(blockedNotice());
          return;
        }
        setPasteOpen(true);
      },
      "freeze-rows": () => {
        const options = [0, 1, 2, 3, 5];
        const index = options.indexOf(frozenRows);
        const next = options[(index + 1) % options.length] ?? 0;
        applyFrozenRows(next);
        setNotice(next === 0 ? "已取消冻结行" : `已冻结 ${next} 行`);
      },
      "reset-row-height": () => resetRowHeight(),
      "reset-column-order": () => {
        persistOrder([]);
        setNotice("列顺序已恢复为表格原始顺序");
      },
      "reset-widths": () => {
        const count = resetWidthCount(loadWidths(), path);
        setManualWidths({});
        saveWidthsBounded({ ...loadWidths(), [path]: {} });
        setNotice(widthResetNotice(count));
      },
      print: () => setPrintOpen(true),
      autofit: () => toggleAutofit(),
      prewarm: () => void prewarmCache(),
      "go-to": () => setGoOpen(true),
      "validate-form": () => setValidateOpen(true),
      gate: () => setGateOpen(true),
      "snapshot-compare": () => setSnapshotOpen(true),
      report: () => setReportOpen(true),
      "insert-formula": () => {
        setFormulaSeed(null);
        setFormulaOpen(true);
      },
      "formula-column": (expression?: string) => {
        setFormulaSeed(expression?.trim() || null);
        setFormulaOpen(true);
      },
      "export-preview": () => void showExportPreview(),
      "export-parts": () => setPartsOpen(true),
      search: () => void runSearch(),
      replace: () => setReplaceOpen(true),
      clean: () => setCleanOpen(true),
      pin: () => setFreezeOpen(true),
      workspace: () => setWorkspaceOpen(true),
      comments: () => setCommentsOpen(true),
      // The cell context menu wired this id locally only, so 插入 → 备注… looked live and did
      // nothing. It now opens for the selected cell, and says what is missing when there is none.
      "add-note": () => {
        if (!selection) {
          setNotice("先选中一个单元格，再添加备注");
          return;
        }
        setNoteTarget({ row: selection.row, col: selection.col });
      },
      dictionary: () => setDictionaryOpen(true),
      daterange: () => setDateRangeOpen(true),
      cellrules: () => setCellRulesOpen(true),
      "import-csv": () => setImportOpen(true),
      multisum: () => setMultiSummaryOpen(true),
      "export-bundle": () => setBundleOpen(true),
      links: () => setLinksOpen(true),
      histogram: () => setHistogramOpen(true),
      timeline: () => setTimelineOpen(true),
      quality: () => setQualityOpen(true),
      outliers: () => setOutlierOpen(true),
      colgroups: () => setGroupsOpen(true),
      filterfav: () => setFavsOpen(true),
      sizetemplates: () => setSizesOpen(true),
      colnotes: () => setNotesOpen(true),
      "autofit-all": () => void autofitVisible(),
      exportname: () => setNameOpen(true),
      imagecolumn: () => setImageOpen(true),
      "reset-view": () => setResetViewOpen(true),
      "reset-size": () => setResetSizeOpen(true),
      "chart-drill": (raw?: string) => {
        if (!raw) return;
        try {
          const picked = JSON.parse(raw) as { column?: string; value?: string };
          if (!picked.column && !picked.value) {
            setHighlight(null);
            setNotice("已清除图表高亮");
            return;
          }
          const clause = drillClause(picked.column ?? "", picked.value ?? "");
          if (!clause) {
            setNotice("这个取值含有筛选分隔符，无法一键筛选");
            return;
          }
          applyClauses([...clauses, clause]);
          setNotice(drillMessage(picked.column ?? "", picked.value ?? ""));
        } catch {
          setNotice("图表筛选参数无法解析");
        }
      },
      "chart-highlight": async (raw?: string) => {
        if (!raw) return;
        try {
          const picked = JSON.parse(raw) as { column?: string; value?: string };
          const clause = drillClause(picked.column ?? "", picked.value ?? "");
          if (!clause) {
            setNotice("这个取值含有筛选分隔符，无法高亮");
            return;
          }
          const counted = await filter(path, clause, 1);
          const state = {
            column: picked.column ?? "",
            value: picked.value ?? "",
            matched: counted.matched,
          };
          setHighlight(state);
          setNotice(highlightMessage(state));
        } catch {
          setNotice("图表高亮参数无法解析");
        }
      },
    };
    return () => {
      commands.current = null;
    };
    // Handlers close over the latest state through the component render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    // `total`/`totalExact` belong here: `runExport` closes over them, and with a saved
    // filter the query never changes after mount, so a missing dependency left the export
    // guard reading 0 rows forever — the menu promised 625,000 rows and the click said
    // "当前筛选没有任何行".
  }, [commands, busy, selection, columns.length, visible.length, query.where, query.order, total, totalExact]);

  const freezeCount = clampFrozenRows(frozenRows, total);
  const split = rowSplit(range.from, range.to, freezeCount);
  const frozenRowsData =
    freezeCount > 0 ? Array.from({ length: split.frozenTo }, (_, index) => index) : [];
  // A compressed row is not `rowHeight` pixels of scroll, so `from * rowHeight` would be a
  // 122M px spacer; there the map's top spacer (the scroll offset itself) is the answer.
  const frozenPad = compressed
    ? range.topPad
    : freezeCount > 0
      ? Math.max(0, range.from - freezeCount) * rowHeight
      : range.topPad;
  const renderedRows = range.to - range.from;
  // Which row a scroll offset means for the paging buttons: 1:1 while the sheet fits, and
  // the compressed map's answer once it does not — otherwise ◀/▶ jump to 27% of the file.
  const rowAtTop = compressed ? rowFromScrollTop(scrollTop, total, rowHeight) : scrollTop / rowHeight;
  const cacheSize = cacheRef.current.size;
  const activeColumn = selection ? columns[selection.col] : undefined;
  const activeLine = lineFor(sampledColumns, activeColumn);
  const exportScope = { path, where: query.where, order: query.order, mode: filterMode };
  // Packing one archive is a plain copy of the sheet: a filter, picked columns, a non-CSV
  // format and a non-UTF-8 encoding are all refused by the server, so the button says "no"
  // (and why) instead of letting a click find out.
  const zipBlocked = zipRefusal({
    scope: exportScope,
    format: partsFormat,
    columns: partsColumns,
    allColumns: columns,
    encoding: partsEncoding,
  });
  const numericColumns = columns.filter((name) => {
    const kind = kinds.get(name) ?? schema?.columns.find((entry) => entry.name === name)?.kind ?? "";
    return kind === "number";
  });
  const pageSetup = normalizeSetup(setupFor(pageStore, path));
  const showsPageLines = pageSetup.showLines;

  const printNow = (config: PrintConfig) => {
    const next = normalizePrintConfig(config, path);
    setPrintConfig(next);
    savePrintConfig(path, next);
    setTimeout(() => globalThis.print?.(), 80);
  };

  return (
    <section className="workbench">
      {selection ? (
        <section className="range-bar">
          <span>
            已选 {rangeSize} 个单元格{rangeSize > rangeCells.length ? "（已按上限截断）" : ""}
          </span>
          <input
            value={rangeValue}
            placeholder="填入每个单元格的值"
            onChange={(event) => setRangeValue(event.target.value)}
            size={18}
          />
          <button onClick={() => void previewRange()} disabled={busy}>
            预览填充
          </button>
          <button onClick={() => void copyWindowMarkdown()} disabled={busy} title="复制当前窗口为 Markdown 表格">
            复制 MD
          </button>
          {selectedRows.size > 0 ? (
            <>
              <button onClick={() => void exportSelectedRows()} disabled={busy} title="导出选中行为 CSV">
                导出选中行 CSV
              </button>
              <button className="chip active" onClick={() => { setSelectedRows(new Set()); setNotice("已清除行选择"); }}>
                {selectionSummary(selectedRows)} ✕
              </button>
            </>
          ) : null}
          <button onClick={() => void copySelection()} disabled={busy}>
            复制
          </button>
          <button
            onClick={() => {
              setFocus(null);
              setPreview(null);
              setPendingRange(null);
            }}
            disabled={busy}
          >
            取消选择
          </button>
        </section>
      ) : null}
      <style>{printPageRule(printConfig)}</style>
      {printChrome(printConfig).header ? (
        <div className="print-chrome print-chrome-header">{printChrome(printConfig).header}</div>
      ) : null}
      {printChrome(printConfig).footer ? (
        <div className="print-chrome print-chrome-footer">{printChrome(printConfig).footer}</div>
      ) : null}
      {toolsOpen ? (
        <aside className="tools-drawer" role="dialog" aria-label="表格工具">
          <header className="tools-drawer-head">
            <strong>表格工具</strong>
            <button className="link-button" onClick={() => setToolsOpen(false)}>
              关闭
            </button>
          </header>
          <div className="tools-drawer-body">
      <header className="tools-flow">
        <button onClick={() => setStart(0)} disabled={busy || scrollTop === 0} title="回到第一行">
          ⏮ 首行
        </button>
        <button onClick={() => setStart(rowAtTop - (viewport / rowHeight))} disabled={busy}>
          ◀
        </button>
        <span className="range">
          第 {range.from + 1}–{range.to} 行 / {totalExact ? "" : "≥"}
          {total.toLocaleString()} · 已绘制 {renderedRows}
        </span>
        <button onClick={() => setStart(rowAtTop + viewport / rowHeight)} disabled={busy}>
          ▶
        </button>
        <button
          onClick={() => setStart(Math.max(0, total - Math.floor(viewport / rowHeight)))}
          disabled={busy || total === 0}
        >
          末行 ⏭
        </button>
        <span className="spacer" />
        {/* Internal counters, kept but explained: 「journal 0 · cache 3」 was four words a reader could not
            act on. The numbers stay for whoever needs them, behind a title that names them. */}
        <span
          className="journal-state"
          title="改动日志条数 · 已缓存行数 · 上次渲染耗时"
        >
          待撤销 {journal?.count ?? 0} · 缓存 {cacheSize} · 渲染 {renderMs}ms
        </span>
        {activeLine ? <span className="stat-line">{statLine(activeLine)}</span> : null}
        <button
          onClick={() => void runHistory("undo")}
          disabled={busy || !journal?.canUndo}
          title={hasLiveEdit(activity) ? "撤销上一次改动" : "没有可撤销的改动了"}
        >
          ↶ 撤销
        </button>
        <button
          onClick={() => void runHistory("redo")}
          disabled={busy || !journal?.canRedo}
          title="重做刚才撤销的那一步"
        >
          ↷ 重做
        </button>
        <button
          onClick={() => selection && void inspectCell(selection.row, selection.col)}
          disabled={busy || !selection}
        >
          查看单元格
        </button>
        <button onClick={() => void showExportPreview()} disabled={busy} title={busyReason(busy)}>
          预览导出
        </button>
        <button onClick={toggleDensity} title="切换行高">
          {density === "comfortable" ? "紧凑行高" : "舒适行高"}
        </button>
        <button
          className={sparklines ? "chip active" : "chip"}
          onClick={() => setSparklines((value) => !value)}
          title="按可见数值列绘制行内趋势"
        >
          {sparklines ? "隐藏趋势" : "行内趋势"}
        </button>
        <button onClick={() => void autofitVisible()} disabled={busy} title="按当前窗口采样自动调整全部可见列宽">
          自适应列宽
        </button>
        <label className="freeze-rows" title="滚动时把这些行固定在顶部">
          冻结行
          <select
            value={freezeCount}
            onChange={(event) => setFrozenRows(Number(event.target.value))}
          >
            {FROZEN_ROW_OPTIONS.map((count) => (
              <option key={count} value={count}>
                {count === 0 ? "不冻结" : frozenLabel(count)}
              </option>
            ))}
          </select>
        </label>
        <button onClick={() => setBarsOn((current) => !current)} title="在数字单元格后画条形">
          {barsOn ? "行内条形：开" : "行内条形：关"}
        </button>
        <button onClick={toggleSheetLock} title="锁定或解锁这张表的编辑">
          {lockLabel(locked)}
        </button>
        <button onClick={toggleAutofit} title="按屏幕上的文字加宽列">
          {autofit ? "自适应列宽：开" : "自适应列宽：关"}
        </button>
      </header>

      {columns.length > 0 && kindCounts(schema?.columns).length > 0 ? (
        <section className="kind-filter">
          <span className="recent-label">列类型：</span>
          {kindCounts(schema?.columns).map((entry) => (
            <button
              key={entry.kind}
              className={`chip kind-chip kind-${entry.kind}`}
              onClick={() => toggleKindVisibility(entry.kind)}
              title={`显示或隐藏所有${kindLabel(entry.kind)}列`}
            >
              {kindLabel(entry.kind)} {entry.count}
            </button>
          ))}
        </section>
      ) : null}

      {columns.length > 0 ? (
        <section className="column-visibility">
          <span className="recent-label">columns:</span>
          {hidden.length > 0 ? (
            <button className="chip restore-chip" onClick={() => setHiddenPreviewOpen(true)} title="预览并恢复全部列">
              {restoreLabel(hidden)}
            </button>
          ) : null}
          {ordered.map((column) => {
            const isHidden = hidden.includes(column);
            return (
              <span key={column} className="chip-group">
                <button
                  className={isHidden ? "chip hidden" : "chip"}
                  onClick={() => toggleColumnVisibility(column)}
                  title={isHidden ? "show this column" : "hide this column"}
                >
                  {column}
                </button>
                {isHidden ? null : (
                  <>
                    <button
                      className={
                        frozenLayout(visible, frozenColumns).frozen.includes(column)
                          ? "pin chip pinned"
                          : "pin chip"
                      }
                      onClick={() => togglePinColumn(column)}
                      title={pinLabel(visible, frozenColumns, column)}
                    >
                      📌
                    </button>
                    <button
                      className="pin chip"
                      title="筛选这一列"
                      onClick={(event) => {
                        event.stopPropagation();
                        setColMenu({ column, x: event.clientX, y: event.clientY });
                      }}
                    >
                      ▾
                    </button>
                  </>
                )}
              </span>
            );
          })}
        </section>
      ) : null}

      {columns.length > 0 ? (
        <section className="column-filters">
          <select
            value={filterColumn}
            onChange={(event) => {
              const column = event.target.value;
              setFilterColumn(column);
              const kind = schema?.columns.find((c) => c.name === column)?.kind;
              const first = operatorsFor(kind)[0];
              setFilterOp(first ? first.token : "=");
            }}
          >
            <option value="">— column —</option>
            {columns.map((column) => (
              <option key={column} value={column}>
                {column}
                {kinds.get(column) ? ` · ${kindLabel(kinds.get(column))}` : ""}
              </option>
            ))}
          </select>
          <select value={filterOp} onChange={(event) => setFilterOp(event.target.value)}>
            {operatorsFor(
              schema?.columns.find((c) => c.name === filterColumn)?.kind,
            ).map((op) => (
              <option key={op.token} value={op.token}>
                {op.label}
              </option>
            ))}
          </select>
          <input
            value={filterValue}
            placeholder="value"
            onChange={(event) => setFilterValue(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") addColumnFilter();
            }}
            size={14}
            disabled={filterOp === "empty" || filterOp === "notempty"}
          />
          <button onClick={addColumnFilter} disabled={busy || !filterColumn}>
            添加筛选
          </button>
          {clauses.map((clause, index) => (
            <button
              key={`${clause}-${index}`}
              className="chip"
              onClick={() => applyClauses(removeClause(clauses, index))}
              title={`remove this filter (${clause})`}
            >
              {describeClause(clause)} ✕
            </button>
          ))}
        </section>
      ) : null}


      {columns.length > 0 ? (
        <section className="top-values">
          <select value={topColumn} onChange={(event) => setTopColumn(event.target.value)}>
            <option value="">— column —</option>
            {columns.map((column) => (
              <option key={column} value={column}>
                {column}
              </option>
            ))}
          </select>
          <button onClick={() => void loadTop()} disabled={busy || !topColumn}>
            最常见取值
          </button>
          {topList.map((entry) => {
            const clause = clauseForValue(topColumn, entry.value);
            return (
              <button
                key={entry.value}
                className="chip"
                disabled={!clause}
                title={`filter on ${clause}`}
                onClick={() => {
                  if (!clause) return;
                  applyClauses([clause]);
                  setNotice(`已筛选：${describeClause(clause)}`);
                }}
              >
                {entry.value || "（空）"} ×{entry.count}
                {topSampled > 0 ? ` (${countShare(entry.count, topSampled)})` : ""}
              </button>
            );
          })}
        </section>
      ) : null}

      <section className="filters visual">
        <button
          onClick={() => setFilterDialog(columns[0] ?? "")}
          disabled={busy || columns.length === 0}
          title={columnsReason(columns.length, busy)}
          aria-label={columns.length === 0 ? "＋ filter（这张表还没有可用的列）" : "＋ filter"}
        >
          ＋ filter
        </button>
        <button
          onClick={() => setSortOpen(true)}
          disabled={busy || columns.length === 0}
          title={columnsReason(columns.length, busy)}
          aria-label={columns.length === 0 ? "sort（这张表还没有可用的列）" : "sort"}
        >
          sort…
        </button>
        <label className="view-history" title="最近用过的筛选+排序组合">
          history
          <select
            value=""
            onChange={(event) => {
              const index = Number(event.target.value);
              const entry = history[index];
              if (!entry) return;
              setWhereDraft(entry.where);
              setOrderDraft(entry.order);
              setQuery({ where: entry.where, order: entry.order });
              setSort(entry.order ? sortFromOrder(entry.order) : null);
              setNotice(`view: ${viewLabel(entry)}`);
            }}
          >
            <option value="">
              {history.length === 0 ? "还没有保存过的视图" : `已保存 ${history.length} 个视图`}
            </option>
            {history.map((entry, index) => (
              <option key={`${entry.where}-${entry.order}-${index}`} value={index}>
                {viewLabel(entry)}
              </option>
            ))}
          </select>
        </label>
        <button
          onClick={() => setPivotOpen(true)}
          disabled={busy || columns.length === 0}
          title={columnsReason(columns.length, busy)}
          aria-label={columns.length === 0 ? "透视表（这张表还没有可用的列）" : "透视表"}
        >
          透视表…
        </button>
        {/* tooltip 在触屏和键盘下看不到：禁用的那段时间把理由**显示在按钮旁边**。 */}
        {busy || columns.length === 0 ? (
          <span className="filter-hint hint" role="status">
            {columnsReason(columns.length, busy)}
          </span>
        ) : null}
        <label className="filter-mode" title="这些条件如何组合">
          {modeLabel(filterMode)}
          <select
            value={filterMode}
            onChange={(event) => {
              const next = event.target.value as FilterMode;
              setFilterMode(next);
              saveFilterMode(path, next);
              setNotice(modeHint(query.where, next));
            }}
          >
            <option value="all">全部满足（AND）</option>
            <option value="any">任一满足（OR）</option>
          </select>
        </label>
        {clauses.length > 0 ? (
          <span className="clause-chips">
            {clauses.map((clause, index) => (
              <span key={`${clause}-${index}`} className="clause-chip">
                <button
                  className="chip"
                  title={`remove this filter (${clause})`}
                  onClick={() => applyClauses(removeClause(clauses, index))}
                >
                  {describeClause(clause)}
                  <span className="clause-count">{badgeText(clauseCounts, clause)}</span> ×
                </button>
                {clauses.length > 1 ? (
                  <button
                    className="chip-keep"
                    title={`只保留此条件（丢弃其余 ${clauses.length - 1} 条）`}
                    onClick={() => applyClauses(keepOnly(clauses, index))}
                  >
                    只留此条
                  </button>
                ) : null}
              </span>
            ))}
          </span>
        ) : null}
        {clauses.length > 0 ? (
          <button className="chip" onClick={exportFilterCsv} title="把当前筛选导出为 CSV 清单">
            导出筛选 CSV
          </button>
        ) : null}
        <button onClick={clearQuery} disabled={busy}>
          清除筛选
        </button>
        <button className="link-button" onClick={() => setAdvanced(!advanced)}>
          {advanced ? "收起高级" : "高级条件…"}
        </button>
        {advanced ? (
          <>
            <input
              value={whereDraft}
              placeholder="筛选条件（高级）"
              onChange={(event) => setWhereDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") applyQuery();
              }}
              size={26}
            />
            <input
              value={orderDraft}
              placeholder="排序（高级）"
              onChange={(event) => setOrderDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") applyQuery();
              }}
              size={16}
            />
            <button onClick={applyQuery} disabled={busy}>
              应用公式
            </button>
          </>
        ) : null}
        <span className="spacer" />
        <label>
          查找
          <input
            value={searchTerm}
            placeholder="查找内容"
            onChange={(event) => setSearchTerm(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") void runSearch();
            }}
            size={18}
          />
        </label>
        <button onClick={() => void runSearch()} disabled={busy || !searchTerm.trim()}>
          find
        </button>
        <button onClick={() => goToHit(prevHit(hits, searchHit))} disabled={hits.length === 0} title="上一个匹配">
          ◀ hit
        </button>
        <button onClick={() => goToHit(nextHit(hits, searchHit))} disabled={hits.length === 0} title="下一个匹配">
          hit ▶
        </button>
        {hits.length > 0 ? (
          <span className="matched">{hitLabel(hitPosition(hits, searchHit))}</span>
        ) : null}
        <button
          onClick={() => setFindOpen((open) => !open)}
          disabled={hits.length === 0}
          title="列出全部匹配行"
        >
          查找全部
        </button>
        {findOpen && hits.length > 0
          ? (() => {
              const list = findAllList(hits);
              return (
                <div className="find-panel">
                  <span className="hint">{findAllSummary(list, hitsTruncated)}</span>
                  <div className="find-rows">
                    {list.rows.map((row) => (
                      <button
                        key={row}
                        className={searchHit === row ? "find-row active" : "find-row"}
                        onClick={() => {
                          setSearchHit(row);
                          setStart(row);
                          setSelection({ row, col: 0 });
                        }}
                      >
                        {findRowLabel(row)}
                      </button>
                    ))}
                  </div>
                  {list.omitted > 0 ? (
                    <span className="hint">其余命中行请用上一个/下一个逐条查看</span>
                  ) : null}
                </div>
              );
            })()
          : null}
        <select
          value={replaceColumn}
          onChange={(event) => setReplaceColumn(event.target.value)}
        >
          <option value="">— fill column —</option>
          {columns.map((column) => (
            <option key={column} value={column}>
              {column}
            </option>
          ))}
        </select>
        <input
          value={replaceValue}
          placeholder="给匹配的行填入"
          onChange={(event) => setReplaceValue(event.target.value)}
          size={18}
        />
        <button
          onClick={() => void fillMatched()}
          disabled={busy || !searchTerm.trim() || !replaceColumn}
          title="查找命中会作为一次提交，撤销可整体还原"
        >
          填充匹配行
        </button>
        <label>
          row
          <input
            value={rowDraft}
            placeholder="42 或 A42"
            onChange={(event) => setRowDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") jumpToRow(rowDraft);
            }}
            size={10}
          />
        </label>
        <button onClick={() => jumpToRow(rowDraft)} disabled={busy}>
          go
        </button>
        <button onClick={() => setGoOpen(true)} disabled={busy} title="跳到某行或某个单元格">
          跳转到…
        </button>
        {jumpHistory.length > 0 ? (
          <span className="jump-history" title="最近跳转">
            {jumpHistory.slice(-4).map((entry) => (
              <button
                key={entry.row}
                className="chip"
                onClick={() => jumpToRow(String(entry.row + 1))}
              >
                {entry.label}
              </button>
            ))}
            <button
              className="chip jump-clear"
              title="清除最近跳转"
              onClick={() => {
                setNotice(clearJumpNotice(jumpHistory.length));
                setJumpHistory([]);
              }}
            >
              清除
            </button>
          </span>
        ) : null}
        <label className="view-history" title={`${viewCountLine((named[path] ?? []).length)}（本表）`}>
          视图
          <select
            value={namedSelected}
            onChange={(event) => {
              const name = event.target.value;
              setNamedSelected(name);
              const found = findNamed(named, path, name);
              if (!found) return;
              setWhereDraft(found.where);
              setOrderDraft(found.order);
              setQuery({ where: found.where, order: found.order });
              setSort(found.order ? sortFromOrder(found.order) : null);
              setNotice(`视图「${found.name}」已恢复`);
            }}
          >
            <option value="">{viewSelectLabel((named[path] ?? []).length)}</option>
            {(named[path] ?? []).map((entry) => (
              <option key={entry.name} value={entry.name}>
                {entry.name}
              </option>
            ))}
          </select>
        </label>
        {namedSelected ? (
          <span className="hint" title={viewPreview(findNamed(named, path, namedSelected))}>
            {viewPreview(findNamed(named, path, namedSelected))}
          </span>
        ) : null}
        <button className="button-link" onClick={() => setNameDialog(true)}>
          保存视图…
        </button>
        {namedSelected ? (
          <button className="button-link" onClick={() => setDeleteViewOpen(true)}>
            删除此视图
          </button>
        ) : null}
        <span className="matched">
          {matched === null ? "" : `${matched.toLocaleString()} 行匹配`}
          {searchHit !== null
            ? ` · ${hits.length} 行命中，第一处是第 ${searchHit + 1} 行`
            : ""}
        </span>
        {outlierMark ? (
          <button
            className="chip active"
            onClick={() => {
              setOutlierMark(null);
              setNotice("已清除异常值标记");
            }}
          >
            异常值 {outlierMark.column} ✕
          </button>
        ) : null}
        {highlight ? (
          <button
            className="button-link"
            onClick={() => {
              setHighlight(null);
              setNotice(clearHighlightMessage());
            }}
          >
            清除高亮
          </button>
        ) : null}
        <a className="link-button" href={fileUrl(path)}>
          下载文件
        </a>
        <span className="export-note" title={exportCaption(exportScope)}>
          {hasFilter(exportScope) ? "导出当前筛选结果 ↗" : "导出整表 ↗"}
        </span>
        {(() => {
          const edge = exportEdge({ matched, hasFilter: hasFilter(exportScope) });
          return edge.warn ? <span className="export-warn">{edge.warn}</span> : null;
        })()}
        <button className="link-button" onClick={() => runExport("csv")}>
          CSV
        </button>
        <button className="link-button" onClick={() => runExport("xlsx")}>
          xlsx
        </button>
        <button className="link-button" onClick={() => runExport("json")}>
          JSON
        </button>
        <button className="link-button" onClick={() => runExport("ndjson")}>
          NDJSON
        </button>
        <button className="button-link" onClick={() => setExportOpen(true)}>
          导出列…
        </button>
      </section>
          </div>
        </aside>
      ) : null}

      {busy && busyStartedAt > 0 ? (
        <div className="hint busy-line">
          <span className="spinner" aria-hidden="true" />
          {busyMessage("export", nowTick - busyStartedAt)}
        </div>
      ) : null}

      {notice && state !== "error" ? (
        <div className="notice">
          <span>{notice}</span>
          {/* An error's own sentence is the search key: the help panel already explains it, and this is how a
              reader finds that out without being told to go looking. */}
          {onOpenHelp && isErrorNotice(notice) ? (
            <button
              type="button"
              className="notice-help"
              title="在帮助里查这句话"
              onClick={() => onOpenHelp(notice)}
            >
              这是什么意思
            </button>
          ) : null}
          <button
            type="button"
            className="notice-close"
            aria-label="关闭提示"
            title="关掉这条提示"
            onClick={() => {
              setNoticeUndo(null);
              setNotice("");
            }}
          >
            ×
          </button>
          {noticeRetry ? (
            <button
              type="button"
              className="notice-action"
              title="从头再做一遍（不是接着上次的位置继续）"
              onClick={() => {
                const again = noticeRetry;
                setNoticeRetry(null);
                setNotice("");
                again();
              }}
            >
              {noticeRetryLabel}
            </button>
          ) : null}
          {noticeExtra ? (
            <button
              type="button"
              className="notice-action"
              onClick={() => {
                const run = noticeExtra.run;
                setNoticeExtra(null);
                setNotice("");
                run();
              }}
            >
              {noticeExtra.label}
            </button>
          ) : null}
          {noticeUndo && undoAvailable(noticeUndo) ? (
            <button
              type="button"
              className="notice-action"
              onClick={() => {
                setNoticeUndo(null);
                void runHistory("undo");
              }}
            >
              {undoOffer(noticeUndo).label}
            </button>
          ) : null}
          {coordinateFix === "clear-filter" ? (
            <button
              type="button"
              className="notice-action"
              onClick={() => {
                // Clearing the view is the one click that makes the row nameable again.
                setCoordinateFix(null);
                setNotice("");
                setQuery({ where: "", order: "" });
              }}
            >
              清除筛选并排序
            </button>
          ) : null}
        </div>
      ) : null}
      {resizeHint ? (
        <div className="resize-hint" style={{ left: resizeHint.x, top: resizeHint.y }}>
          {resizeHint.label}
        </div>
      ) : null}
      {state === "error" ? (
        <div className="error">
          <strong>{error.message}</strong>
          {/* 两句必须分开读：`strong` 与 `hint` 都是行内元素，不加分隔会连成
              「找不到这个文件检查请求里的字段」——12-17 实测。 */}
          {error.hint ? <span className="hint">{" — "}{error.hint}</span> : null}
          <button className="small" onClick={() => void refreshMeta()} disabled={busy}>
            重试
          </button>
        </div>
      ) : null}
      {state === "loading" && total === 0 ? (
        <div className={loadingMessage({ elapsedMs: nowTick - loadStartedAt, total, name: path.split("/").pop() }).slow ? "hint loading-line slow" : "hint loading-line"}>
          {loadingMessage({ elapsedMs: nowTick - loadStartedAt, total, name: path.split("/").pop() }).spinning ? (
            <span className="spinner" aria-hidden="true" />
          ) : null}
          {loadingMessage({ elapsedMs: nowTick - loadStartedAt, total, name: path.split("/").pop() }).text}
        </div>
      ) : null}
      {state === "ready" && total === 0 ? (
        (() => {
          const empty = emptySheetState({
            total,
            columnCount: columns.length,
            hasFilter: query.where !== "",
            sheetError,
          });
          return (
            <div className="empty">
              <strong>{empty.title}</strong>
              <span className="hint">{empty.hint}</span>
              {/* The help door explains the feature; this one undoes the condition that
                  emptied the table, in the place the person is already looking. */}
              {empty.clearable ? (
                <button className="link-button state-clear" onClick={clearWhere}>
                  清除筛选，看全部行
                </button>
              ) : null}
              {/* The stuck screens are exactly where help needs a door, not a shortcut. */}
              {empty.helpQuery ? (
                <button className="link-button" onClick={() => onHelp?.(empty.helpQuery)}>
                  看看「{empty.helpQuery}」怎么弄
                </button>
              ) : null}
            </div>
          );
        })()
      ) : null}

      {changedElsewhere ? (
        <div className="changed-elsewhere" role="alert">
          <span>
            {changedSource && changedJournal
              ? bothChangedSentence()
              : changedSource
                ? sourceChangedSentence()
                : changedElsewhereSentence()}
          </span>
          <button
            className="link-button"
            onClick={() => {
              setChangedElsewhere(false);
              reloadSheet(true);
            }}
            title="重新读一遍这张表（会留在你现在看的位置）"
          >
            刷新看最新值
          </button>
          <button
            className="link-button"
            onClick={() => {
              // 先不管：收起提示，并把这次的 stamp 当作已知——只有**新的**变化才再提醒。
              knownStamp.current = pendingStamp.current ?? knownStamp.current;
              knownSourceStamp.current = pendingSourceStamp.current ?? knownSourceStamp.current;
              pendingStamp.current = null;
              pendingSourceStamp.current = null;
              setChangedElsewhere(false);
              setChangedJournal(false);
              setChangedSource(false);
            }}
            title="继续看当前这份数据，不再提示这次变化"
          >
            先不管
          </button>
        </div>
      ) : null}

      {staleJournal ? (
        <div className="stale-journal" role="alert">
          <span>
            <strong>这张表有一条比它还旧的编辑记录。</strong>{" "}
            {staleJournalSentence(staleJournal)}
            <br />
            <span className="hint">
              想保住这些编辑：先用「导出 ▾」存一份（导出会把编辑一起写进去），再丢弃；工具不会替你决定。
            </span>
          </span>
          <button
            className="link-button"
            onClick={() => {
              // 仍然应用：默认就是这样，点一下只是把提示收起来。
              setDiscardArmed(false);
              setStaleJournal(null);
            }}
            title={staleJournalChoices().keep}
          >
            仍然应用
          </button>
          <button
            className={discardArmed ? "danger link-button" : "link-button danger"}
            onClick={() => {
              // 不可撤销的动作先反问一次；第一次点不改磁盘。
              if (!discardArmed) {
                setDiscardArmed(true);
                return;
              }
              setDiscardArmed(false);
              void (async () => {
                try {
                  const result = await discardJournal(path);
                  setStaleJournal(null);
                  setNotice(`已丢弃这条编辑记录（${result.discarded} 条），这张表现在读的是磁盘原文`);
                } catch (problem) {
                  setNotice(`丢弃失败：${formatError(problem)}`, true);
                }
              })();
            }}
            title={discardArmed ? discardArmedTitle() : staleJournalChoices().discard}
          >
            {discardLabel(discardArmed)}
          </button>
        </div>
      ) : null}

      {firstRunVisible ? (
        // Three usable next steps instead of a menu bar and a wall of numbers.
        <div className="first-run" role="note">
          <span className="first-run-lead">这张表已经打开，先试一件事：</span>
          {/* 三件事都在演示这张表；用户真正想做的通常是「换成我自己的」——把它说出来，否则他得自己找到「文件」菜单。 */}
          <span className="hint first-run-own">换成你自己的表格：文件 → 打开表格…（或点右上角 ⚙ 选文件夹）</span>
          {FIRST_RUN_STEPS.map((step) => (
            <button
              key={step.id}
              className="first-run-step"
              title={step.why}
              onClick={() => {
                if (step.id === "export-sample") {
                  // The first-run step must not depend on a popup either: blocked popups
                  // make the very first thing a new user tries look broken.
                  void (async () => {
                    try {
                      const response = await fetch(filteredExportUrl(exportScope, "csv", undefined, 1000));
                      if (!response.ok) throw new Error("示例导出失败：服务端没有给出可读原因；可以先打开完整表再试");
                      const blob = await response.blob();
                      const href = URL.createObjectURL(blob);
                      const anchor = document.createElement("a");
                      anchor.href = href;
                      anchor.download = "示例-前1000行.csv";
                      document.body.appendChild(anchor);
                      anchor.click();
                      document.body.removeChild(anchor);
                      setTimeout(() => URL.revokeObjectURL(href), 1000);
                      setNotice("已导出前 1,000 行；确认无误后再导全表");
                    } catch (problem) {
                      setNotice(`示例导出失败：${formatError(problem)}`);
                    }
                  })();
                  return;
                }
                if (step.id === "filter") {
                  setFilterDialog(columns[0] ?? "");
                  return;
                }
                // `panel:*` commands are the shell's (it owns the drawer), not this component's: looking only in
                // commands.current made 统计某一列 a button that did nothing at all.
                if (step.id.startsWith("panel:")) {
                  onPanel?.(step.id.slice("panel:".length));
                  return;
                }
                // 目录体检的对话框归外壳所有：这里只把「用户点了」这件事交回去，
                // 直接走 commands.current 会像之前「统计某一列」那样变成点了没反应的按钮。
                if (step.id === "folder-health") {
                  onFolderHealth?.();
                  return;
                }
                commands?.current?.[step.id]?.();
              }}
            >
              {step.label}
            </button>
          ))}
          <button
            className="link-button first-run-dismiss"
            onClick={() => {
              dismissFirstRun();
              setFirstRunDismissed(true);
            }}
          >
            不用了
          </button>
        </div>
      ) : null}

      {/* The density class shrinks the cell padding: a table row cannot be shorter than
          its content, so setting a smaller height alone does nothing. */}
      <div className={density === "compact" ? "grid-shell density-compact" : "grid-shell"}>
      <div
        className="grid-wrap virtual"
        ref={scrollRef}
        tabIndex={0}
        data-grid-focus={gridFocus}
        data-active-cell={gridActiveCell ?? undefined}
        onFocus={(event) => {
          // Focus landing on a child control is not "the sheet has focus": a ring on the
          // box would then sit around a control the user is not looking at.
          setGridFocusOwner(event.target === event.currentTarget ? "grid" : "child");
        }}
        onBlur={(event) => {
          const next = event.relatedTarget as Node | null;
          setGridFocusOwner(next && event.currentTarget.contains(next) ? "child" : "none");
        }}
        onScroll={(event) => {
          onScroll(event);
          const node = event.currentTarget;
          const edges = overflowEdges(node.scrollLeft, node.clientWidth, node.scrollWidth);
          setOverflow((current) =>
            current.left === edges.left && current.right === edges.right ? current : edges,
          );
        }}
        data-more-left={overflow.left ? "true" : "false"}
        data-more-right={overflow.right ? "true" : "false"}
        data-overflow-hint={overflowHint(overflow)}
        onKeyDown={(event) => {
          // The grid itself takes navigation keys, so a selected cell can be moved
          // without opening the editor (F2/Enter still opens it). Keys pressed while a
          // child control (header funnel, editor input…) owns the focus are its own:
          // swallowing Tab there would trap the tab order inside the sheet.
          if (ownsKeys(event.target as HTMLElement)) return;
          if (event.target !== event.currentTarget) return;
          if (!selection) {
            if (!startsSelection(event.key) || total === 0 || columns.length === 0) return;
            event.preventDefault();
            // Start where the user is looking, not at A1: a cursor the ring cannot
            // point at (because the row is off-screen) is the same lie as a second ring.
            const row = rowFromScrollTop(scrollTop, total, rowHeight);
            setSelection({ row, col: 0 });
            reportActive(row, 0);
            return;
          }
          if (opensEditor(event.key)) {
            // A single click only selects; Enter/F2 is the deliberate "edit this cell".
            event.preventDefault();
            beginEdit(selection.row, selection.col, cellText(selection.row, selection.col));
            return;
          }
          if (moveSelection(event.key, event.shiftKey, event.ctrlKey || event.metaKey)) {
            event.preventDefault();
          }
        }}
        data-locked={sheetLocked() ? "true" : "false"}
      >
        <table
          className={
            gridClassName(presetFor(presetStore, path)) +
            (showsPageLines ? " show-page-lines" : "")
          }
        >
          <thead ref={headRef}>
            <tr>
              <th className="row-number" style={{ width: rowNoWidth, minWidth: rowNoWidth }} title="行号列">
                #
                <span
                  className="row-resize"
                  title="拖动改行高，双击恢复"
                  onMouseDown={(event) => {
                    event.preventDefault();
                    beginRowResize(event.clientY);
                  }}
                  onDoubleClick={(event) => {
                    event.stopPropagation();
                    resetRowHeight();
                  }}
                />
              </th>
              {visible.map((column) => {
                const pinned = frozen.frozen.includes(column);
                return (
                  <th
                    key={column}
                    data-column={column}
                    title={headerHint(displayName(aliases, path, column), kindLabel(kindOf(schema?.columns, column)))}
                    className={(pinned ? "frozen sortable" : "sortable") + (dragColumn === column ? " dragging" : "")}
                    draggable
                    onDragStart={(event) => {
                      setDragColumn(column);
                      event.dataTransfer.setData("text/plain", column);
                      event.dataTransfer.effectAllowed = "move";
                    }}
                    onDragEnd={() => setDragColumn(null)}
                    onDragOver={(event) => {
                      if (dragColumn && dragColumn !== column) event.preventDefault();
                    }}
                    onDrop={(event) => {
                      event.preventDefault();
                      onDropColumn(column);
                    }}
                    aria-sort={ariaSortFor(column, query.order)}
                    onClick={() => toggleSort(column)}
                    onContextMenu={(event) => {
                      event.preventDefault();
                      event.stopPropagation();
                      setConfirmDropColumn(null);
                      setColumnMenu({ x: event.clientX, y: event.clientY, column });
                    }}
                    style={{
                      width: widths[columns.indexOf(column)] ?? undefined,
                      left: pinned
                        ? (pinnedLefts[column] ?? offsets[columns.indexOf(column)])
                        : undefined,
                    }}
                  >
                    {renamingColumn === column ? (
                      <input
                        className="column-rename"
                        aria-label={`列名「${column}」`}
                        autoFocus
                        value={renameDraft}
                        title="回车改名，Esc 取消"
                        onClick={(event) => event.stopPropagation()}
                        onMouseDown={(event) => event.stopPropagation()}
                        onChange={(event) => setRenameDraft(event.target.value)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") {
                            event.preventDefault();
                            void commitColumnRename();
                          }
                          if (event.key === "Escape") {
                            event.preventDefault();
                            setRenamingColumn(null);
                          }
                        }}
                        onBlur={() => setRenamingColumn(null)}
                      />
                    ) : (
                      displayName(aliases, path, column)
                    )}
                    {isWidthLocked(loadWidths(), path, column) ? (
                      <span className="width-lock" title={lockBadgeTitle(column)} aria-label="列宽已锁定">
                        🔒
                      </span>
                    ) : null}
                    {(() => {
                      const forced = overrideFor(typeOverrides, path, column);
                      const badge = typeBadge(effectiveKind(kinds.get(column), forced));
                      return (
                        <span
                          className={`type-badge tone-${badge.tone}`}
                          title={badgeTitle(column, effectiveKind(kinds.get(column), forced))}
                        >
                          {badge.short}
                        </span>
                      );
                    })()}
                    <button
                      className="funnel"
                      type="button"
                      aria-label={funnelLabel(column)}
                      title={`${funnelLabel(column)}（Tab 聚焦，Enter 或空格打开）`}
                      onClick={(event) => {
                        event.stopPropagation();
                        setFilterDialog(column);
                      }}
                    >
                      {/* A funnel, not ▼: a triangle in a header reads as 降序,
                          which is what the header click already does. */}
                      <svg viewBox="0 0 12 12" aria-hidden="true" focusable="false">
                        <path
                          d="M1.6 2.4h8.8L7.1 6.6v3.4L4.9 8.9V6.6L1.6 2.4z"
                          fill="none"
                          stroke="currentColor"
                          strokeWidth="1.3"
                          strokeLinejoin="round"
                        />
                      </svg>
                    </button>
                    {/* Chinese, like every other label: "number" in a Chinese header read
                        as a stray word from another application. */}
                    {kinds.get(column) ? (
                      <em className={`kind kind-${kindOf(schema?.columns, column)}`}>
                        {kindLabel(kindOf(schema?.columns, column))}
                      </em>
                    ) : null}
                    {sortArrow(sort, column)}
                    <span
                      className="col-resize"
                      title="拖动改列宽，双击恢复"
                      onMouseDown={(event) => {
                        event.preventDefault();
                        event.stopPropagation();
                        beginResize(column, event.clientX, widths[columns.indexOf(column)] ?? 80);
                      }}
                      onDoubleClick={(event) => {
                        event.stopPropagation();
                        void fitColumn(column);
                      }}
                      onClick={(event) => event.stopPropagation()}
                    />
                  </th>
                );
              })}
            </tr>
          </thead>
          {frozenRowsData.length > 0 ? (
            <tbody className="frozen-body">
              {frozenRowsData.map((rowNumber) => {
                const block = cacheRef.current.get(Math.floor(rowNumber / BLOCK_SIZE));
                const row = block?.[rowNumber % BLOCK_SIZE];
                const layout = frozenLayout(visible, frozenColumns);
                return (
                  <tr
                    key={`frozen-${rowNumber}`}
                    className="frozen-row"
                    style={{ height: configuredHeight, top: frozenTop(headerHeight, rowNumber, rowHeight) }}
                  >
                    <td
                    className="row-number"
                    style={{ width: rowNoWidth }}
                    title="点一下查看整行"
                    onClick={() => setDetailRow(rowNumber)}
                  >
                    {fileRow(rowNumber) + 1}
                  </td>
                    {visible.map((columnName, colIndex) => {
                      const originalIndex = columns.indexOf(columnName);
                      const value = row?.[originalIndex];
                      return (
                        <td
                          key={colIndex}
                          style={{
                            width: widths[originalIndex] ?? undefined,
                            left: layout.frozen.includes(columnName)
                              ? offsets[originalIndex]
                              : undefined,
                            background: colorFor(rules, columnName, value ?? "") ?? undefined,
                          }}
                          className={layout.frozen.includes(columnName) ? "frozen" : ""}
                        >
                          <span className="cell-text">
                            {formatValue(value ?? "…", ruleFor(numberRules, columnName))}
                          </span>
                        </td>
                      );
                    })}
                  </tr>
                );
              })}
            </tbody>
          ) : null}
          <tbody>
            <tr className="spacer" style={{ height: frozenPad }} aria-hidden>
              <td colSpan={columns.length + 1} />
            </tr>
            {Array.from({ length: renderedRows }, (_, offset) => {
              const rowNumber = range.from + offset;
              if (rowNumber < split.frozenTo) return null;
              const blockRows = cacheRef.current.get(Math.floor(rowNumber / BLOCK_SIZE));
              const row = blockRows?.[rowNumber % BLOCK_SIZE];
              const highlighted =
                highlight !== null && rowMatches(row ?? [], columns, highlight);
              return (
                <tr
                  key={rowNumber}
                  style={{ height: configuredHeight }}
                  className={
                    (jumpRow === rowNumber ? "jump " : "") +
                    (highlighted ? "chart-hit " : "") +
                    (isHit(hits, rowNumber) ? "hit" : "") +
                    (showsPageLines && endsRowPage(rowNumber, pageSetup.rowsPerPage)
                      ? "page-break-bottom"
                      : "")
                  }
                >
                  <td
                    className={"row-number" + (selectedRows.has(rowNumber) ? " row-selected" : "")}
                    style={{ width: rowNoWidth }}
                    title="点击选择此行，Shift+点击选择连续范围"
                    onClick={(event) => {
                      if (event.shiftKey && rowAnchor.current !== null) {
                        setSelectedRows(toggleRange(selectedRows, rowAnchor.current, rowNumber));
                      } else {
                        setSelectedRows(toggleRow(selectedRows, rowNumber));
                        rowAnchor.current = rowNumber;
                      }
                    }}
                  >
                    {fileRow(rowNumber) + 1}
                    {sparklines ? (
                      <svg className="sparkline" viewBox="0 0 44 14" role="img" aria-label="行趋势">
                        <polyline
                          points={sparklinePoints(
                            numericSeries(row ?? [], columns, visible, kinds),
                            44,
                            12,
                          )}
                          fill="none"
                          stroke="#2f6fed"
                          strokeWidth="1.5"
                        />
                        <title>
                          {sparklineLabel(numericSeries(row ?? [], columns, visible, kinds))}
                        </title>
                      </svg>
                    ) : null}
                  </td>
                  {visible.map((columnName, colIndex) => {
                    const originalIndex = columns.indexOf(columnName);
                    const value = row?.[originalIndex];
                    // Selected is not the same as editing: the input only exists while a
                    // draft does, so a refused edit cannot look like an open editor.
                    const selected =
                      selection?.row === rowNumber && selection?.col === originalIndex;
                    const editing = selected && draft !== null;
                    return (
                      <td
                        key={colIndex}
                        id={cellDomId(rowNumber, originalIndex, scope)}
                        onClick={(event) =>
                          selectCell(rowNumber, originalIndex, event.shiftKey)
                        }
                        onDoubleClick={() => beginEdit(rowNumber, originalIndex, value ?? "")}
                        onContextMenu={(event) => {
                          event.preventDefault();
                          setSelection({ row: rowNumber, col: originalIndex });
                          reportActive(rowNumber, originalIndex, value ?? "");
                          setCellMenu({
                            x: event.clientX,
                            y: event.clientY,
                            row: rowNumber,
                            col: originalIndex,
                          });
                        }}
                        className={
                          (outlierMark &&
                          columnName === outlierMark.column &&
                          isOutlier(Number(value ?? ""), outlierMark.bounds)
                            ? "outlier "
                            : "") +
                          (editing ? "editing " : "") +
                          (selected ? "cell-selected " : "") +
                          (inRange(rowNumber, originalIndex) ? "selected " : "") +
                          (frozen.frozen.includes(columnName) ? "frozen " : "") +
                          (showsPageLines && endsColPage(originalIndex, pageSetup.colsPerPage)
                            ? "page-break-right "
                            : "") +
                          (value === undefined ? "loading" : "") +
                          (comments[path]?.[cellAddress(rowNumber, originalIndex)] ? "has-note " : "")
                        }
                        style={{
                          width: widths[originalIndex] ?? undefined,
                          left: frozen.frozen.includes(columnName)
                            ? offsets[originalIndex]
                            : undefined,
                          background: colorFor(rules, columnName, value ?? "") ?? undefined,
                        }}
                      >
                        {editing ? (
                          <>
                          <input
                            ref={inputRef}
                            value={draft ?? ""}
                            onChange={(event) => setDraft(event.target.value)}
                            onKeyDown={(event) => {
                              if (moveSelection(event.key, event.shiftKey, event.ctrlKey || event.metaKey)) {
                                event.preventDefault();
                                return;
                              }
                              if (event.key === "Enter") void stageEdit();
                              if (event.key === "Escape") {
                                setDraft(null);
                                setSelection(null);
                                setPreview(null);
                                setPendingRange(null);
                                setCancelCount((current) => bumpCancel(current));
                                setNotice(cancelNotice());
                              }
                            }}
                            onBlur={() => {
                              if (pendingOps === null) void stageEdit();
                            }}
                            list={`cell-suggest-${originalIndex}`}
                          />
                          <datalist id={`cell-suggest-${originalIndex}`}>
                            {suggestValues(sampledColumns, columnName).map((suggestion) => (
                              <option key={suggestion} value={suggestion} />
                            ))}
                          </datalist>
                          </>
                        ) : (
                          <>
                            {barsOn ? (
                              <span
                                className="data-bar"
                                style={{
                                  width: `${barPercent(value ?? "", barScales.find((scale) => scale.column === columnName)) ?? 0}%`,
                                }}
                              />
                            ) : null}
                            <span
                              className="cell-text"
                              style={
                                styleFor(colStyles, path, columnName).color
                                  ? { color: styleFor(colStyles, path, columnName).color }
                                  : undefined
                              }
                            >
                              {imageColumns[path] === columnName && isImageUrl(value ?? "") ? (
                                <img
                                  className="cell-thumb"
                                  src={value}
                                  alt=""
                                  loading="lazy"
                                  referrerPolicy="no-referrer"
                                  title="图片缩略图"
                                />
                              ) : (
                                formatValue(value ?? "…", ruleFor(numberRules, columnName))
                              )}
                            </span>
                            {comments[path]?.[cellAddress(rowNumber, originalIndex)] ? (
                              <span
                                className="note-dot"
                                title={comments[path]?.[cellAddress(rowNumber, originalIndex)]}
                              >
                                ●
                              </span>
                            ) : null}
                          </>
                        )}
                      </td>
                    );
                  })}
                </tr>
              );
            })}
            <tr className="spacer" style={{ height: range.bottomPad }} aria-hidden>
              <td colSpan={columns.length + 1} />
            </tr>
          </tbody>
        </table>
      </div>
      {overflow.right ? (
        <span className="overflow-cue right" aria-hidden="true" title={overflowHint(overflow)}>
          ›
        </span>
      ) : null}
      {overflow.left ? (
        <span className="overflow-cue left" aria-hidden="true" title={overflowHint(overflow)}>
          ‹
        </span>
      ) : null}
      </div>

      {partsOpen ? (
        // Every volume as a real download, in order. The count comes from the sheet, not
        // from a guess, so "50 volumes" is the number of files the user will actually get.
        <div className="dialog-backdrop" onClick={() => setPartsOpen(false)}>
          <section className="dialog" onClick={(event) => event.stopPropagation()}>
            <DialogKeys onClose={() => setPartsOpen(false)} />
            <header className="section-head">
              <h2>分卷导出</h2>
              <button className="link-button" onClick={() => setPartsOpen(false)}>
                关闭
              </button>
            </header>
            <p className="hint">{partsLead(matched && matched > 0 ? matched : total, partsLimit)}</p>
            {(() => {
              const rows = matched && matched > 0 ? matched : total;
              const edge = exportEdge({ matched: rows, hasFilter: hasFilter(exportScope) });
              const warning = partWarning(partCount(rows, partsLimit));
              return (
                <>
                  {edge.warn || warning ? <p className="export-warn">{edge.warn || warning}</p> : null}
                  {edge.blocked ? <p className="hint">{edge.blocked}</p> : null}
                </>
              );
            })()}
            <div className="parts-options">
              {/* The number of files is the one thing people come here to change. */}
              <label>
                每卷行数
                <select
                  value={partsLimit}
                  onChange={(event) => {
                    const next = savePartLimit(globalThis.localStorage ?? null, Number(event.target.value));
                    setPartsLimit(next);
                    // Volume numbers restart, so a half-finished batch would skip rows.
                    setBatch(emptyBatch());
                  }}
                >
                  {PART_LIMITS.map((option) => (
                    <option key={option} value={option}>
                      {partLimitLabel(option)}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                格式
                <select
                  value={partsFormat}
                  onChange={(event) => {
                    const next = event.target.value as typeof partsFormat;
                    setPartsFormat(next);
                    // xlsx and JSON cannot be GBK; keeping the choice would describe a
                    // file that does not exist.
                    if (!encodingOptionsFor(next).some((option) => option.id === partsEncoding)) {
                      setPartsEncoding("utf-8");
                    }
                  }}
                >
                  {PART_FORMATS.map((format) => (
                    <option key={format.id} value={format.id}>
                      {format.label}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                编码
                <select
                  value={partsEncoding}
                  disabled={encodingOptionsFor(partsFormat).length === 1}
                  onChange={(event) => setPartsEncoding(event.target.value)}
                >
                  {encodingOptionsFor(partsFormat).map((option) => (
                    <option key={option.id} value={option.id}>
                      {option.label}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            {/* IQ 1: which columns go into every volume, in the order picked. */}
            <details className="parts-columns">
              <summary>
                选列（当前 {partsColumnOrder(partsColumns ?? columns, columns).length} / {columns.length} 列）
              </summary>
              <div className="parts-column-list">
                {columns.map((column) => {
                  const picked = partsColumnOrder(partsColumns ?? columns, columns);
                  return (
                    <label key={column}>
                      <input
                        type="checkbox"
                        checked={picked.includes(column)}
                        onChange={(event) => {
                          const current = partsColumnOrder(partsColumns ?? columns, columns);
                          const next = event.target.checked
                            ? [...current, column]
                            : current.filter((name) => name !== column);
                          setPartsColumns(next.length === 0 ? [] : next);
                          setBatch(emptyBatch());
                        }}
                      />
                      {column}
                    </label>
                  );
                })}
              </div>
            </details>
            {/* Two or three volumes: the links at the bottom are already correct, but
                the person came here to get volume 1 and volume 2 — put them where the
                click is instead of making them scroll to the list. */}
            {(() => {
              const parts = exportParts(matched && matched > 0 ? matched : total, partsLimit);
              const quick = quickPartLinks(parts);
              if (quick.length === 0) return null;
              return (
                <div className="parts-batch parts-quick">
                  {quick.map((part) => {
                    const name = partFileName(
                      path,
                      partsFormat,
                      part.index,
                      partsEncoding === "utf-8" ? undefined : partsEncoding,
                    );
                    return (
                      <a
                        key={part.index}
                        className="button-link"
                        href={filteredExportUrl(
                          exportScope,
                          partsFormat,
                          partsColumnsParam(partsColumns ?? columns, columns),
                          part.count,
                          partsEncoding === "utf-8" ? undefined : partsEncoding,
                          part.start,
                        )}
                        download={name}
                        onClick={() => {
                          setNotice(
                            exportNotice(
                              downloadNote(partFacts(part.index, parts.length, name)),
                              exportByteNote({
                                edits: journal?.count ?? 0,
                                where: exportScope.where,
                                order: exportScope.order,
                                format: partsFormat,
                                columns: partsColumnsParam(partsColumns ?? columns, columns),
                              }),
                            ),
                          );
                        }}
                      >
                        下载第 {part.index} 卷
                      </a>
                    );
                  })}
                </div>
              );
            })()}
            {/* Fifty downloads is fifty chances to give up; the server can stream every
                volume into one archive, so offer that as the first choice. */}
            <div className="parts-batch">
              {/* Packing is a plain copy: with a filter, picked columns, a non-CSV format or
                  a non-UTF-8 encoding there is nothing the server would accept, so the
                  button is off and the reason is on screen instead of a 400 after the click. */}
              <button
                className="button-link"
                disabled={batchRunning || zipRunning || zipBlocked !== null}
                title={zipBlocked ?? undefined}
                onClick={() => void deliverZip()}
              >
                {zipRunning
                  ? zipStatusText({ received: 0, total: null }, false, zipParts)
                  : zipPackLabel(partCount(matched && matched > 0 ? matched : total, partsLimit))}
              </button>
              {zipBlocked !== null ? (
                <>
                  <span className="hint zip-blocked">{zipBlocked}</span>
                  {/* 拒绝文案让用户「清掉所选列」，那就给出这一下点击。 */}
                  {partsColumns ? (
                    <button
                      className="link-button"
                      onClick={() => {
                        setPartsColumns(null);
                        setBatch(emptyBatch());
                      }}
                    >
                      改回全部列
                    </button>
                  ) : null}
                </>
              ) : zipRunning ? (
                <>
                  <span className="hint zip-progress">
                    {zipStatusText(zipProgress ?? { received: 0, total: null }, false, zipParts)}
                  </span>
                  <button
                    className="link-button"
                    onClick={() => zipAbort.current?.abort()}
                  >
                    取消打包
                  </button>
                </>
              ) : zipFailure ? (
                <>
                  <span className="hint zip-failure">{zipFailure}</span>
                  <button className="link-button" onClick={() => void deliverZip(false)}>
                    从头重下
                  </button>
                </>
              ) : zipProgress && zipProgress.received > 0 ? (
                <>
                  <span className="hint">
                    上次已收下 {formatBytes(zipProgress.received)}
                  </span>
                  <button className="link-button" onClick={() => void deliverZip(true)}>
                    继续打包（只下缺的部分）
                  </button>
                  <button className="link-button" onClick={() => void deliverZip(false)}>
                    从头开始
                  </button>
                </>
              ) : (
                <span className="hint">
                  一次请求、一个文件；CSV 分卷会被压进同一个 zip，少点五十次下载。
                </span>
              )}
            </div>
            {/* IQ 2 + 3: one button for the whole set, with a line that says how far it got. */}
            <div className="parts-batch">
              <button
                className="button-link"
                disabled={batchRunning}
                onClick={() => void deliverParts(1)}
              >
                {batchRunning ? "正在按序下载…" : "全部下载（按序）"}
              </button>
              <span className="hint">{batchProgress(exportParts(matched && matched > 0 ? matched : total, partsLimit), batch)}</span>
              {nextPart(exportParts(matched && matched > 0 ? matched : total, partsLimit), batch) && !batchRunning ? (
                <button
                  className="link-button"
                  onClick={() => {
                    const remaining = pendingParts(exportParts(matched && matched > 0 ? matched : total, partsLimit), batch);
                    void deliverParts(remaining[0]?.index ?? 1);
                  }}
                >
                  继续从第 {nextPart(exportParts(matched && matched > 0 ? matched : total, partsLimit), batch)?.index} 卷开始
                </button>
              ) : null}
            </div>
            {/* IQ 4: only the failed volume is retried; finished ones stay finished. */}
            {batch.failed.length > 0 ? (
              <ul className="parts-failed">
                {batch.failed.map((entry) => (
                  <li key={entry.index}>
                    <span>
                      第 {entry.index} 卷失败：{entry.reason}
                    </span>
                    <button
                      className="link-button"
                      onClick={() => void deliverParts(entry.index)}
                    >
                      只重试这一卷
                    </button>
                  </li>
                ))}
              </ul>
            ) : null}
            {exportParts(matched && matched > 0 ? matched : total, partsLimit).length > 8 ? (
              <p className="hint parts-jump">
                共 {exportParts(matched && matched > 0 ? matched : total, partsLimit).length} 卷；知道卷号可以直接跳：
                <input
                  value={partWanted}
                  onChange={(event) => setPartWanted(event.target.value)}
                  placeholder="卷号"
                  inputMode="numeric"
                  size={4}
                  aria-label="按卷号下载"
                />
                <button
                  className="link-button"
                  onClick={() => {
                    const parts = exportParts(matched && matched > 0 ? matched : total, partsLimit);
                    const wanted = partAt(parts, Number(partWanted));
                    if (!wanted) {
                      setNotice(`没有第 ${partWanted || "?"} 卷——这张表一共 ${parts.length} 卷`, true);
                      return;
                    }
                    const name = partFileName(
                      path,
                      partsFormat,
                      wanted.index,
                      partsEncoding === "utf-8" ? undefined : partsEncoding,
                    );
                    const href = filteredExportUrl(
                      exportScope,
                      partsFormat,
                      partsColumnsParam(partsColumns ?? columns, columns),
                      wanted.count,
                      partsEncoding === "utf-8" ? undefined : partsEncoding,
                      wanted.start,
                    );
                    setNotice(downloadNote(partFacts(wanted.index, parts.length, name)));
                    window.open(href, "_blank", "noopener");
                  }}
                >
                  下载这一卷
                </button>
              </p>
            ) : null}
            <ul className="export-parts">
              {exportParts(matched && matched > 0 ? matched : total, partsLimit).map((part) => (
                <li key={part.index}>
                  <span>{part.label}</span>
                  <a
                    className="link-button"
                    href={filteredExportUrl(
                      exportScope,
                      partsFormat,
                      partsColumnsParam(partsColumns ?? columns, columns),
                      part.count,
                      partsEncoding === "utf-8" ? undefined : partsEncoding,
                      part.start,
                    )}
                    download={partFileName(
                      path,
                      partsFormat,
                      part.index,
                      partsEncoding === "utf-8" ? undefined : partsEncoding,
                    )}
                    onClick={() => {
                      const name = partFileName(
                        path,
                        partsFormat,
                        part.index,
                        partsEncoding === "utf-8" ? undefined : partsEncoding,
                      );
                      const parts = partCount(matched && matched > 0 ? matched : total);
                      // One volume is a file the user keeps, so it owes the same
                      // "these are original / rebuilt bytes" sentence as the plain buttons.
                      setNotice(
                        exportNotice(
                          downloadNote(partFacts(part.index, parts, name)),
                          exportByteNote({
                            edits: journal?.count ?? 0,
                            where: exportScope.where,
                            order: exportScope.order,
                            format: partsFormat,
                            columns: partsColumnsParam(partsColumns ?? columns, columns),
                          }),
                        ),
                      );
                    }}
                  >
                    下载这一卷
                  </a>
                </li>
              ))}
            </ul>
          </section>
        </div>
      ) : null}

      {exportRows ? (
        <section className="export-preview">
          <span className="matched">{previewSummary(exportRows, PREVIEW_LIMIT)}</span>
          {previewTruncated(exportRows, PREVIEW_LIMIT) ? (
            <span className="hint">文件里的行数比这里显示的多</span>
          ) : null}
          <button className="link-button" onClick={() => setExportRows(null)}>
            关闭
          </button>
          <pre className="export-lines">{previewLines(exportRows).join("\n")}</pre>
        </section>
      ) : null}

      {detail ? (
        <section className="cell-detail">
          <span className="matched">{describeCell(detail)}</span>
          <code className="cell-value">{displayValue(detail)}</code>
          <button className="link-button" onClick={() => setDetail(null)}>
            关闭
          </button>
        </section>
      ) : null}

      {journal && journal.operations.length > 0 ? (
        <section className="journal-view">
          <span className="matched">{journalSummary(journal)}</span>
          {editHistory.length > 0 ? (
            <span className="hint" title={editLines(editHistory).join("\n")}>
              {editSummary(editHistory)}
            </span>
          ) : null}
          {lastOperation(journal) ? (
            <span className="hint">last: {lastOperation(journal)}</span>
          ) : null}
          <ul className="journal-list">
            {operationLines(journal)
              .slice(-8)
              .map((line, index) => (
                <li key={`${index}-${line}`}>{line}</li>
              ))}
          </ul>
        </section>
      ) : null}

      {columnMenu ? (
        <ul
          className="context-menu column-menu"
          style={{ left: columnMenu.x, top: columnMenu.y }}
          onMouseDown={(event) => event.stopPropagation()}
        >
          {confirmDropColumn === columnMenu.column ? (
            <>
              <li className="column-menu-note">
                删除「{columnMenu.column}」：{query.where ? `当前筛选下的 ${total} 行` : `整张表 ${total} 行`}都会少这一列。
                可撤销；撤销后列和数据都回来。
              </li>
              <li>
                <button onClick={() => void dropOneColumn(columnMenu.column)}>删除这一列</button>
                <button onClick={closeColumnMenu}>取消</button>
              </li>
            </>
          ) : (
            <>
              <li>
                <button
                  onClick={() => {
                    setRenamingColumn(columnMenu.column);
                    setRenameDraft(columnMenu.column);
                    closeColumnMenu();
                  }}
                >
                  重命名这一列…
                </button>
              </li>
              <li>
                <button onClick={() => setConfirmDropColumn(columnMenu.column)}>删除这一列…</button>
              </li>
            </>
          )}
        </ul>
      ) : null}

      {commands ? (
        <ContextMenu
          menu={cellMenu}
          disabled={
            cellMenu
              ? Object.fromEntries(
                  cellMenuItems({
                    value: cellText(cellMenu.row, cellMenu.col),
                    column: columns[cellMenu.col] ?? "",
                    hasComment: getComment(comments, path, cellMenu.row, cellMenu.col).trim() !== "",
                  })
                    .filter((item) => item.disabledReason !== "")
                    .map((item) => [menuIdFor(item.id), item.disabledReason]),
                )
              : {}
          }
          onClose={() => setCellMenu(null)}
          onRun={(id) => {
            if (!cellMenu) return;
            const column = columns[cellMenu.col] ?? "";
            const cellValue = cellText(cellMenu.row, cellMenu.col);
            if (id === "edit-cell") beginEdit(cellMenu.row, cellMenu.col, cellValue);
            if (id === "filter-value") {
              // 单元格值来自数据，不是手敲的：`city= paris` 与 `city=paris` 是两组不同的行。
              const clause = buildClause(column, "=", cellValue, true);
              if (clause) {
                applyClauses([clause]);
                setNotice(`已筛选：${describeClause(clause)}`);
              } else {
                setNotice("这个单元格是空的；在筛选对话框里选一个值");
                setFilterDialog(column);
              }
            }
            if (id === "sort-asc" || id === "sort-desc") {
              const dir = id === "sort-asc" ? "asc" : "desc";
              const order = `${column}:${dir}`;
              setOrderDraft(order);
              setSort({ column, direction: dir });
              setQuery({ where: joinClauses(clauses), order });
            }
            if (id === "insert-row-above") {
              void runRowOp(insertAboveOp(cellMenu.row), rowOpsLabel("above", cellMenu.row));
            }
            if (id === "insert-row-below") {
              void runRowOp(insertBelowOp(cellMenu.row), rowOpsLabel("below", cellMenu.row));
            }
            if (id === "delete-row") {
              setPendingDeleteRow(cellMenu.row);
              setCellMenu(null);
            }
            if (id === "add-note") {
              setNoteTarget({ row: cellMenu.row, col: cellMenu.col });
            }
            if (id === "copy") {
              void copySelection();
            }
            if (id === "copy-row") {
              // The whole row, tab separated, ready to paste into a spreadsheet.
              const row = selectionRowText(cellMenu.row);
              void copyText(row, `已复制第 ${cellMenu.row + 1} 行（${columns.length} 列）`);
              setCellMenu(null);
              return;
            }
            if (id === "inspect-cell") {
              void inspectCell(cellMenu.row, cellMenu.col);
            }
            setCellMenu(null);
          }}
        />
      ) : null}

      {filterDialog ? (
        <FilterDialog
          columns={columns}
          kinds={kinds}
          initialColumn={filterDialog}
          loadValues={async (column) => {
            try {
              const grouped = await groupBy({
                path,
                by: column,
                agg: `${column}:count`,
                maxGroups: VALUE_OPTIONS,
                desc: true,
              });
              return { options: valueOptions(grouped.rows), sampled: false };
            } catch {
              // Very high-cardinality columns exceed the group cap; fall back to
              // the sampled top values /stats already computed, labelled as sample.
              const sampled = await fetchStats(path, 5_000);
              return sampledValueSource(sampled.columns, column);
            }
          }}
          onAdd={(clause) => {
            const next = clauses.includes(clause) ? clauses : [...clauses, clause];
            applyClauses(next);
            setNotice(`已筛选：${describeClause(clause)}`);
          }}
          onAddValues={(values, column) => {
            const built = buildValueFilter(column, values);
            if (built.clauses.length === 0) return;
            const next = [...clauses];
            for (const clause of built.clauses) if (!next.includes(clause)) next.push(clause);
            applyClauses(next);
            setNotice(
              `已筛选：${describeValueList(column, values)}${
                built.skipped.length > 0 ? `（${built.skipped.length} 个值含逗号，未纳入）` : ""
              }`,
            );
            setFilterDialog(null);
          }}
          onClose={() => setFilterDialog(null)}
        />
      ) : null}
      {deleteViewOpen && namedSelected ? (
        <DeleteViewDialog
          name={namedSelected}
          onClose={() => setDeleteViewOpen(false)}
          onConfirm={() => {
            const name = namedSelected;
            setNamed((current) => {
              const next = removeNamed(current, path, name);
              saveNamed(next);
              return next;
            });
            setNamedSelected("");
            setDeleteViewOpen(false);
            setNotice(deleteViewDone(name));
          }}
        />
      ) : null}
      {nameDialog ? (
        <NameViewDialog
          current={namedSelected}
          suggested={suggestViewName((named[path] ?? []).map((entry) => entry.name))}
          existing={(named[path] ?? []).map((entry) => entry.name)}
          onClose={() => setNameDialog(false)}
          onSave={(name) => {
            setNamed((current) => {
              const next = upsertNamed(current, path, { name, where: query.where, order: query.order });
              saveNamed(next);
              return next;
            });
            setNamedSelected(name);
            setNotice(`视图「${name}」已保存`);
          }}
        />
      ) : null}
      {aliasTarget ? (
        <AliasDialog
          column={aliasTarget}
          value={aliasFor(aliases, path, aliasTarget)}
          onClose={() => setAliasTarget(null)}
          onSave={(alias) => {
            const next = setAlias(aliases, path, aliasTarget, alias);
            setAliases(next);
            saveAliases(next);
            setNotice(alias === "" ? `${aliasTarget}: alias cleared` : `${aliasTarget} → ${alias}`);
          }}
        />
      ) : null}
      {exportOpen ? (
        <ExportColumnsDialog
          columns={ordered}
          scope={exportScope}
          matched={matched}
          total={totalExact ? total : null}
          edits={journal?.count ?? 0}
          onClose={() => setExportOpen(false)}
          onOpenParts={(picked) => {
            // Carry the pick across: the volumes should write the columns the user just
            // chose, not silently go back to every column. null means "all of them".
            setPartsColumns(picked.length < columns.length ? picked : null);
            setExportOpen(false);
            setPartsOpen(true);
          }}
        />
      ) : null}
      {detailRow !== null
        ? (() => {
            const block = cacheRef.current.get(Math.floor(detailRow / BLOCK_SIZE));
            const row = block?.[detailRow % BLOCK_SIZE];
            const fields = rowDetail(ordered, visible, row, columns);
            const notes = fields
              .map((field) => {
                const address = cellAddress(detailRow, columns.indexOf(field.column));
                const note = comments[path]?.[address];
                return note ? `${address}: ${note}` : "";
              })
              .filter(Boolean)
              .join(" · ");
            return (
              <RowDetailPanel
                rowNumber={detailRow}
                fields={fields}
                notes={notes}
                onClose={() => setDetailRow(null)}
                onCopy={(text) => {
                  void navigator.clipboard?.writeText(text);
                  setNotice("已把整行复制为 TSV");
                }}
              />
            );
          })()
        : null}
      {pendingDeleteRow !== null ? (
        <div className="dialog-backdrop" onClick={() => setPendingDeleteRow(null)}>
          <section className="dialog danger-dialog" onClick={(event) => event.stopPropagation()}>
            <DialogKeys onClose={() => setPendingDeleteRow(null)} />
            <h2>删除整行</h2>
            <p className="hint">
              {dangerPrompt("delete-row", pendingDeleteRow + 1, { cols: columns.length }).question}
            </p>
            <p className="hint">{dangerPrompt("delete-row", 0).recovery}</p>
            <div className="dialog-actions">
              <button
                className="danger"
                onClick={() => {
                  const row = pendingDeleteRow;
                  setPendingDeleteRow(null);
                  if (row !== null) void runRowOp(deleteRowOp(row), rowOpsLabel("delete", row), "delete-row");
                }}
              >
                {dangerPrompt("delete-row", 0).confirm}
              </button>
              <button className="link-button" onClick={() => setPendingDeleteRow(null)}>
                取消
              </button>
            </div>
          </section>
        </div>
      ) : null}
      {noteTarget ? (
        <CommentDialog
          row={noteTarget.row}
          col={noteTarget.col}
          value={getComment(comments, path, noteTarget.row, noteTarget.col)}
          replies={repliesFor(replyStore, path, cellAddress(noteTarget.row, noteTarget.col))}
          onClose={() => setNoteTarget(null)}
          onSave={(text) => {
            const next = setComment(comments, path, noteTarget.row, noteTarget.col, text);
            setComments(next);
            saveComments(next);
            setNotice(text.trim() === "" ? "批注已删除" : "批注已保存（只在这台浏览器）");
          }}
          onReply={(text) => {
            const address = cellAddress(noteTarget.row, noteTarget.col);
            const next = addReply(replyStore, path, address, text);
            setReplyStore(next);
            saveReplies(next);
            setNotice(`已添加回复：${repliesFor(next, path, address).length} 条`);
          }}
          onDeleteReply={(index) => {
            const address = cellAddress(noteTarget.row, noteTarget.col);
            const next = removeReply(replyStore, path, address, index);
            setReplyStore(next);
            saveReplies(next);
            setNotice(`剩余回复：${repliesFor(next, path, address).length} 条`);
          }}
        />
      ) : null}
      {notesOpen ? (
        <ColumnNotesDialog
          columns={columns}
          notes={columnNotesFor(colNotes, path)}
          onSave={(next) => {
            const store = { ...colNotes, [path]: next };
            setColNotes(store);
            persistColumnNotes(store);
            setNotice(`已保存 ${Object.keys(next).length} 列说明`);
          }}
          onClose={() => setNotesOpen(false)}
        />
      ) : null}
      {resetSizeOpen ? (
        <ResetSizeDialog
          onClose={() => setResetSizeOpen(false)}
          onApply={() => {
            setManualWidths({});
            saveWidthsBounded({ ...loadWidths(), [path]: {} });
            setManualHeight(null);
            saveHeights(clearStoredHeight(loadHeights(), path));
            setResetSizeOpen(false);
            setNotice(sizeResetDone());
          }}
        />
      ) : null}
      {hiddenPreviewOpen ? (
        <HiddenColumnsDialog
          hidden={hidden}
          onClose={() => setHiddenPreviewOpen(false)}
          onRestore={() => {
            restoreColumns();
            setHiddenPreviewOpen(false);
          }}
        />
      ) : null}
      {resetViewOpen ? (
        <ResetViewDialog
          onClose={() => setResetViewOpen(false)}
          onApply={() => {
            applyClauses([]);
            setOrderDraft("");
            setQuery({ where: "", order: "" });
            setHidden([]);
            saveHidden(setHiddenFor(loadHidden(), path, []));
            setManualWidths({});
            saveWidthsBounded({ ...loadWidths(), [path]: {} });
            setManualHeight(null);
            saveHeights(clearStoredHeight(loadHeights(), path));
            setResetViewOpen(false);
            setNotice(resetSummary());
          }}
        />
      ) : null}
      {imageOpen ? (
        <ImageColumnDialog
          columns={columns}
          current={imageColumns[path] ?? ""}
          onClose={() => setImageOpen(false)}
          onApply={(column) => {
            const next = { ...imageColumns };
            if (column === "") delete next[path];
            else next[path] = column;
            setImageColumns(next);
            persistImageColumns(next);
            setImageOpen(false);
            setNotice(column === "" ? "已关闭图片列" : `已启用图片列：${column}`);
          }}
        />
      ) : null}
      {nameOpen ? (
        <ExportNameDialog
          path={path}
          template={nameTemplate}
          onClose={() => setNameOpen(false)}
          onSave={(next) => {
            setNameTemplate(next);
            persistExportName(next);
            setNotice(`导出命名已设为 ${next}`);
          }}
        />
      ) : null}
      {sizesOpen ? (
        <SizeTemplatesDialog
          templates={sizeTemplatesFor(sizes, path)}
          widths={manualWidths}
          height={manualHeight}
          onClose={() => setSizesOpen(false)}
          onSave={(name, widths, height) => {
            const next = saveSizeTemplate(sizes, { name, path, widths, height });
            setSizes(next);
            persistSizeTemplates(next);
            setNotice(`已保存尺寸模板：${name}`);
          }}
          onApply={(template) => {
            setManualWidths(template.widths);
            saveWidthsBounded({ ...loadWidths(), [path]: template.widths });
            setManualHeight(template.height);
            const heights = loadHeights();
            saveHeights(
              template.height === null
                ? clearStoredHeight(heights, path)
                : setStoredHeight(heights, path, template.height),
            );
            setSizesOpen(false);
            setNotice(`已套用尺寸模板：${template.name}`);
          }}
          onDelete={(name) => {
            const next = removeSizeTemplate(sizes, name);
            setSizes(next);
            persistSizeTemplates(next);
            setNotice(`已删除尺寸模板：${name}`);
          }}
        />
      ) : null}
      {favsOpen ? (
        <FilterFavouritesDialog
          path={path}
          clauses={clauses}
          mode={filterMode}
          favourites={filterFavsFor(favs, path)}
          onClose={() => {
            setFavsOpen(false);
            if (restoreFocusTarget() === "grid") scrollRef.current?.focus();
          }}
          onImport={(incoming) => {
            const merged = mergeFavs(favs, incoming);
            setFavs(merged.map);
            persistFilterFavs(merged.map);
            setNotice(importNotice(merged.added, merged.skipped));
          }}
          onCreate={(name, saved, savedMode) => {
            const next = saveFilterFav(favs, { name, path, clauses: saved, mode: savedMode });
            setFavs(next);
            persistFilterFavs(next);
            setNotice(`已收藏筛选：${name}`);
          }}
          onRename={(from, to) => {
            const next = renameFilterFav(favs, from, to);
            if (next === favs) return;
            setFavs(next);
            persistFilterFavs(next);
            setNotice(renameFavNotice(from, to.trim()));
          }}
          onApply={(fav) => {
            applyClauses(fav.clauses);
            setFilterMode(fav.mode);
            saveFilterMode(path, fav.mode);
            setFavsOpen(false);
            setNotice(favApplyNotice(fav, null));
            const where = joinClauses(fav.clauses);
            if (where !== "") {
              fetchRows({ path, start: 0, count: 1, ...modeParam(where, fav.mode) })
                .then((response) => setNotice(favApplyNotice(fav, response.total)))
                .catch(() => setNotice(favApplyNotice(fav, null)));
            }
          }}
          onDelete={(name) => {
            const next = removeFilterFav(favs, name);
            setFavs(next);
            persistFilterFavs(next);
            setNotice(`已删除筛选收藏：${name}`);
          }}
        />
      ) : null}
      {groupsOpen ? (
        <ColumnGroupsDialog
          columns={columns}
          groups={groupsFor(columnGroups, path)}
          onClose={() => setGroupsOpen(false)}
          onCreate={(name, selected) => {
            const next = saveGroup(columnGroups, { name, path, columns: selected, collapsed: false });
            setColumnGroups(next);
            persistColumnGroups(next);
            setNotice(`已创建分组：${name}（${selected.length} 列）`);
          }}
          onToggle={(group) => {
            const collapse = !group.collapsed;
            const nextHidden = groupHidden(hidden, group, collapse);
            const nextGroups = saveGroup(columnGroups, { ...group, collapsed: collapse });
            setHidden(nextHidden);
            saveHidden(setHiddenFor(loadHidden(), path, nextHidden));
            setColumnGroups(nextGroups);
            persistColumnGroups(nextGroups);
            setNotice(collapse ? `已折叠 ${group.name}` : `已展开 ${group.name}`);
          }}
          onDelete={(name) => {
            const next = removeGroup(columnGroups, name);
            setColumnGroups(next);
            persistColumnGroups(next);
            setNotice(`已删除分组：${name}`);
          }}
        />
      ) : null}
      {outlierOpen ? (
        <OutlierDialog
          path={path}
          onClose={() => setOutlierOpen(false)}
          onMark={(column, bounds) => {
            setOutlierMark({ column, bounds });
            setOutlierOpen(false);
            setNotice(`已标记 ${column} 的 IQR 异常值`);
          }}
        />
      ) : null}
      {qualityOpen ? (
        <QualityDialog path={path} onClose={() => setQualityOpen(false)} />
      ) : null}
      {timelineOpen ? (
        <TimelineDialog path={path} onClose={() => setTimelineOpen(false)} />
      ) : null}
      {histogramOpen ? (
        <HistogramDialog path={path} onClose={() => setHistogramOpen(false)} />
      ) : null}
      {linksOpen ? (
        <LinkColumnDialog
          path={path}
          columns={columns}
          onClose={() => setLinksOpen(false)}
        />
      ) : null}
      {bundleOpen ? (
        <ExportBundleDialog
          path={path}
          where={query.where}
          order={query.order}
          columns={visible}
          windowRows={range.to - range.from}
          onClose={() => setBundleOpen(false)}
        />
      ) : null}
      {multiSummaryOpen ? (
        <MultiSummaryDialog
          path={path}
          files={files}
          onClose={() => setMultiSummaryOpen(false)}
        />
      ) : null}
      {importOpen ? (
        <ImportDialog
          path={path}
          files={files}
          onClose={() => setImportOpen(false)}
          onOpenFile={(next) => {
            setImportOpen(false);
            onOpenFile?.(next);
          }}
        />
      ) : null}
      {cellRulesOpen ? (
        <CellRulesDialog
          columns={columns}
          rules={cellRules}
          onClose={() => setCellRulesOpen(false)}
          onSave={(next) => {
            setCellRules(next);
            saveCellRules(path, next);
            setNotice(`已保存 ${next.length} 条校验规则`);
          }}
        />
      ) : null}
      {dateRangeOpen ? (
        <DateRangeDialog
          columns={(schema?.columns ?? []).map((column) => ({ name: column.name, kind: column.kind ?? "text" }))}
          onClose={() => setDateRangeOpen(false)}
          onApply={(next) => {
            setDateRangeOpen(false);
            if (next.length > 0) void applyClauses([...clauses, ...next]);
          }}
        />
      ) : null}
      {dictionaryOpen ? (
        <DataDictionaryDialog
          path={path}
          schema={schema?.columns ?? []}
          sampled={sampledColumns}
          notes={columnNotesFor(colNotes, path)}
          onClose={() => setDictionaryOpen(false)}
        />
      ) : null}
      {commentsOpen ? (
        <CommentsDialog
          path={path}
          columns={columns}
          store={comments}
          onClose={() => setCommentsOpen(false)}
          onJump={(row, col) => {
            setCommentsOpen(false);
            setSelection({ row, col });
            setJumpRow(row);
            setStart(row);
            const node = scrollRef.current;
            const top = compressed ? scrollTopForRow(row, total, rowHeight) : row * rowHeight;
            if (node) node.scrollTop = Math.max(0, top - node.clientHeight / 3);
            setNotice(`批注位置：${cellAddress(row, col)}`);
          }}
          onDelete={(address) => {
            const forPath = { ...(comments[path] ?? {}) };
            delete forPath[address];
            const next = { ...comments, [path]: forPath };
            setComments(next);
            saveComments(next);
            setNotice(`已删除批注 ${address}`);
          }}
        />
      ) : null}
      {workspaceOpen ? (
        <WorkspaceDialog
          snapshots={snapshotsFor(workspaces, path)}
          current={{
            path,
            widths: manualWidths,
            frozen: frozenColumns,
            clauses,
            mode: filterMode,
            order,
            hidden: [...hidden],
            charts: (() => {
              try {
                return localStorage.getItem(`csvx.charts.v1:${path}`) ?? "";
              } catch {
                return "";
              }
            })(),
          }}
          onClose={() => setWorkspaceOpen(false)}
          onSave={(name, snapshot) => {
            const next = saveWorkspace(workspaces, { ...snapshot, name });
            setWorkspaces(next);
            persistWorkspaces(next);
            setNotice(`已保存工作区：${name}`);
          }}
          onApply={(snapshot) => {
            setManualWidths(snapshot.widths);
            saveWidthsBounded({ ...loadWidths(), [path]: snapshot.widths });
            setFrozenColumns(snapshot.frozen);
            writeFrozen(path, snapshot.frozen);
            setFilterMode(snapshot.mode as FilterMode);
            saveFilterMode(path, snapshot.mode as FilterMode);
            setClauses(snapshot.clauses);
            setWhereDraft(joinClauses(snapshot.clauses));
            setQuery({ where: joinClauses(snapshot.clauses), order: query.order });
            setOrder(snapshot.order);
            const orderMap = loadOrderMap();
            orderMap[path] = snapshot.order;
            saveOrderMap(orderMap);
            const hiddenMap = setHiddenFor(loadHidden(), path, snapshot.hidden);
            saveHidden(hiddenMap);
            setHidden(snapshot.hidden);
            try {
              if (snapshot.charts) localStorage.setItem(`csvx.charts.v1:${path}`, snapshot.charts);
              window.dispatchEvent(new CustomEvent("csvx-charts-changed", { detail: { path } }));
            } catch {
              // Charts stay as they are when storage is unavailable.
            }
            setWorkspaceOpen(false);
            setNotice(`已恢复工作区：${snapshot.name}`);
          }}
          onDelete={(name) => {
            const next = removeWorkspace(workspaces, name);
            setWorkspaces(next);
            persistWorkspaces(next);
            setNotice(`已删除工作区：${name}`);
          }}
        />
      ) : null}
      {freezeOpen ? (
        <FreezeDialog
          columns={visible}
          initial={frozenColumns}
          onClose={() => setFreezeOpen(false)}
          onApply={(columns) => {
            const next = freezePrefix(visible, columns.length);
            setFrozenColumns(next);
            writeFrozen(path, next);
            setFreezeOpen(false);
            setNotice(next.length === 0 ? "已解除冻结列" : `冻结前 ${next.length} 列：${next.join(" · ")}`);
          }}
        />
      ) : null}
      {cleanOpen ? (
        <CleanDialog
          path={path}
          columns={columns}
          onClose={() => setCleanOpen(false)}
          onSplitApplied={(message) => {
            setCleanOpen(false);
            void afterWrite(message, "split");
            setVersion((value) => value + 1);
          }}
          onOpenFile={(next) => {
            setCleanOpen(false);
            onOpenFile?.(next);
          }}
        />
      ) : null}
      {replaceOpen ? (
        <ReplaceDialog
          path={path}
          columns={columns}
          onClose={() => setReplaceOpen(false)}
          onApplied={(message) => {
            setReplaceOpen(false);
            void afterWrite(message, "replace");
            setVersion((value) => value + 1);
          }}
        />
      ) : null}
      {pasteOpen && selection ? (
        <PasteDialog
          path={path}
          row={selection.row}
          col={selection.col}
          columns={columns}
          total={total}
          onClose={() => setPasteOpen(false)}
          // The dialog already promises "one transaction" and the journal holds one block, so the
          // notice can offer the same undo the keyboard paste does.
          onApplied={(message) => void afterWrite(message, "paste")}
        />
      ) : null}
      {printOpen ? (
        <PrintDialog
          path={path}
          where={query.where}
          order={query.order}
          visible={range.to - range.from}
          config={printConfig}
          onPrint={printNow}
          onClose={() => setPrintOpen(false)}
        />
      ) : null}
      {convertOpen ? (
        <ConvertDialog
          path={path}
          where={query.where}
          onClose={() => setConvertOpen(false)}
        />
      ) : null}
      {numberOpen ? (
        <NumberFormatDialog
          columns={columns}
          kinds={kinds}
          rules={numberRules}
          onChange={changeNumbers}
          onClose={() => setNumberOpen(false)}
        />
      ) : null}
      {formatOpen ? (
        <ConditionalFormatDialog
          path={path}
          columns={columns}
          kinds={kinds}
          rules={rules}
          onChange={changeRules}
          onClose={() => setFormatOpen(false)}
        />
      ) : null}
      {ruleManagerOpen ? (
        <RuleManagerDialog
          path={path}
          rules={rules}
          onChange={changeRules}
          onClose={() => setRuleManagerOpen(false)}
        />
      ) : null}
      {nameManagerOpen ? (
        <NameManagerDialog
          path={path}
          selection={nameSelection}
          store={nameStore}
          onChange={changeNames}
          onJump={jumpToName}
          onClose={() => setNameManagerOpen(false)}
        />
      ) : null}
      {presetOpen ? (
        <StylePresetDialog
          current={presetFor(presetStore, path)}
          onPick={(id) => {
            const next = withPreset(presetStore, path, id);
            setPresetStore(next);
            savePresetStore(next);
            setNotice(`表格样式：${presetLabel(id)}`);
          }}
          onClose={() => setPresetOpen(false)}
        />
      ) : null}
      {pageOpen ? (
        <PageSetupDialog
          path={path}
          totalRows={total}
          totalCols={columns.length}
          setup={pageSetup}
          onApply={(next) => {
            const store = withSetup(pageStore, path, next);
            setPageStore(store);
            savePageSetupStore(store);
            setNotice(
              next.showLines
                ? pageSummary(total, columns.length, next)
                : `已隐藏分页线（每页 ${next.rowsPerPage} 行 × ${next.colsPerPage} 列）`,
            );
            setPageOpen(false);
          }}
          onClose={() => setPageOpen(false)}
        />
      ) : null}
      {freezePaneOpen ? (
        <FreezePaneDialog
          visibleColumns={visible}
          frozenRows={frozenRows}
          frozenColumns={frozenColumns}
          onApply={(plan: FreezePanePlan) => {
            applyFrozenRows(plan.rows);
            setFrozenColumns(plan.columns);
            writeFrozen(path, plan.columns);
            setNotice(paneSummary(plan.rows, plan.columns.length));
          }}
          onClose={() => setFreezePaneOpen(false)}
        />
      ) : null}
      {rangeOpen ? (
        <RangeFilterDialog
          path={path}
          columns={numericColumns}
          onApply={(next, message) => {
            if (next.length === 0) return;
            const merged = [...clauses];
            for (const clause of next) if (!merged.includes(clause)) merged.push(clause);
            applyClauses(merged);
            setNotice(`已筛选：${message}`);
          }}
          onClose={() => setRangeOpen(false)}
        />
      ) : null}
      {colMenu ? (
        <ColumnQuickMenu
          path={path}
          column={colMenu.column}
          x={colMenu.x}
          y={colMenu.y}
          onAdd={(clause) => void applyClauses([...clauses, clause])}
          onMore={() => setFilterDialog(colMenu.column ?? "")}
          style={styleFor(colStyles, path, colMenu.column ?? "")}
          sample={sampledColumns.find((entry) => entry.name === colMenu.column) ?? null}
          onFocus={() => focusOnColumn(colMenu.column ?? "")}
          onAlias={() => setAliasTarget(colMenu.column ?? "")}
          filterText={columnFilterText(query.where, colMenu.column ?? "")}
          typeLabel={typeCopyLabel(schema?.columns.find((entry) => entry.name === (colMenu.column ?? ""))?.kind)}
          typeOverrideLabel={overrideLabel(
            schema?.columns.find((entry) => entry.name === (colMenu.column ?? ""))?.kind,
            overrideFor(typeOverrides, path, colMenu.column ?? ""),
          )}
          typeForced={overrideFor(typeOverrides, path, colMenu.column ?? "") !== null}
          onForceType={(forced) => {
            const column = colMenu.column ?? "";
            const next = setTypeOverride(typeOverrides, path, column, forced);
            setTypeOverrides(next);
            saveTypeOverrides(next);
            setNotice(`${column}: ${forced === null ? "back to inferred type" : `marked as ${forced}`}`);
          }}
          typeText={typeCopyText(
            colMenu.column ?? "",
            effectiveKind(
              schema?.columns.find((entry) => entry.name === (colMenu.column ?? ""))?.kind,
              overrideFor(typeOverrides, path, colMenu.column ?? ""),
            ),
          )}
          onCopyType={() => {
            const column = colMenu.column ?? "";
            const kind = effectiveKind(
              schema?.columns.find((entry) => entry.name === column)?.kind,
              overrideFor(typeOverrides, path, column),
            );
            void navigator.clipboard?.writeText(typeCopyText(column, kind));
            setNotice(`${column}：已复制数据类型`);
          }}
          onDuplicates={() => {
            const column = colMenu.column ?? "";
            groupBy({ path, by: column, agg: `${column}:count`, maxGroups: 100 })
              .then((result) => {
                const dupes = duplicateValues(result.rows);
                if (dupes.length === 0) {
                  setNotice(`${column}: 本列没有重复值`);
                  return;
                }
                const next = duplicateClauses(
                  column,
                  dupes.map((entry) => entry.value),
                );
                setFilterMode("any");
                saveFilterMode(path, "any");
                applyClauses(next);
                setNotice(`${column}: ${duplicateHint(dupes.length)}`);
              })
              .catch((problem: unknown) => setNotice(formatError(problem)));
          }}
          onCopyTop={() => {
            const column = colMenu.column ?? "";
            groupBy({
              path,
              by: column,
              agg: `${column}:count`,
              maxGroups: FREQUENCY_LIMIT,
              order: `count_${column}`,
              desc: true,
            })
              .then((result) => {
                void navigator.clipboard?.writeText(frequencyCopyText(result.rows));
                setNotice(`${column}: ${frequencyHint(result.rows.length)}`);
              })
              .catch((problem: unknown) => setNotice(formatError(problem)));
          }}
          onCopyValues={() => {
            const column = colMenu.column ?? "";
            groupBy({ path, by: column, agg: `${column}:count`, maxGroups: VALUE_COPY_LIMIT })
              .then((result) => {
                const text = valuesCopyText(result.rows);
                void navigator.clipboard?.writeText(text);
                setNotice(`${column}: ${valuesCopyHint(result.rows.length)}`);
              })
              .catch((problem: unknown) => setNotice(formatError(problem)));
          }}
          onPeek={() => setPeekColumn(colMenu.column ?? "")}
          barsHidden={isColumnBarHidden(barHidden, path, colMenu.column ?? "")}
          onToggleBars={() => {
            const column = colMenu.column ?? "";
            const next = toggleColumnBar(barHidden, path, column);
            setBarHidden(next);
            saveBarHidden(next);
            setNotice(
              isColumnBarHidden(next, path, column)
                ? `${column}: bars hidden`
                : `${column}: bars shown`,
            );
          }}
          onClearFilter={() => {
            const column = colMenu.column ?? "";
            const next = clausesWithoutColumn(clauses, column);
            applyClauses(next);
            setNotice(`${column}：已清掉筛选`);
          }}
          onSort={(direction) => {
            const column = colMenu.column ?? "";
            setQuery({ where: query.where, order: sortOrderFor(column, direction) });
            setSort({ column, direction });
            setNotice(`${column}: ${direction === "asc" ? "升序" : "降序"}`);
          }}
          widthLocked={isWidthLocked(loadWidths(), path, colMenu.column ?? "")}
          onWidthLock={() => {
            const column = colMenu.column ?? "";
            const index = columns.indexOf(column);
            const current = widths[index] ?? 0;
            const locked = lockWidth(loadWidths(), path, column, current);
            saveWidthsBounded(locked.store);
            setManualWidths((values) => ({ ...values, [column]: locked.width }));
            setNotice(`${column}：列宽已锁定为 ${locked.width}px`);
          }}
          onWidthReset={() => resetColumnWidth(colMenu.column ?? "")}
          onBatchStyle={(target) => {
            const kinds: Record<string, string> = {};
            for (const entry of schema?.columns ?? []) kinds[entry.name] = entry.kind ?? "text";
            const targets = targetColumns(columns, kinds, target);
            if (targets.length === 0) {
              setNotice("没有同类列可套用");
              return;
            }
            const style = styleFor(colStyles, path, colMenu.column ?? "");
            const next = applyStyleBatch(colStyles, path, targets, style);
            setColStyles(next);
            saveStyles(next);
            setNotice(batchLabel(target, targets.length));
          }}
          onStyle={(patch) => {
            const next = setStyle(
              colStyles,
              path,
              colMenu.column,
              { ...styleFor(colStyles, path, colMenu.column), ...patch },
            );
            setColStyles(next);
            saveStyles(next);
          }}
          onClose={() => setColMenu(null)}
        />
      ) : null}
      {goOpen ? (
        <GoToDialog
          total={total}
          columns={columns}
          onClose={() => setGoOpen(false)}
          onGo={(row, col, shown) => {
            // This dialog used to announce "row 1000000" and leave the grid at the top:
            // an English sentence with no jump behind it. Route it through the same code
            // the inline box uses, so the scroll, the history and the wording match.
            jumpToRow(String(shown));
            setJumpRow(row);
            if (col !== null) setSelection({ row, col });
          }}
        />
      ) : null}
      {peekColumn ? (
        <ColumnPeekDialog path={path} column={peekColumn} onClose={() => setPeekColumn(null)} />
      ) : null}
      {formulaOpen ? (
        <FormulaColumnDialog
          path={path}
          seedFormula={formulaSeed}
          columns={columns}
          onClose={() => {
            setFormulaOpen(false);
            setFormulaSeed(null);
          }}
          onApplied={(message) => {
            setNotice(`已添加公式列：${message}`);
            cacheRef.current.clear();
            pendingRef.current.clear();
            setVersion((value) => value + 1);
          }}
        />
      ) : null}
      {reportOpen ? (
        <ReportBuilderDialog
          path={path}
          columns={columns}
          files={files}
          onClose={() => setReportOpen(false)}
        />
      ) : null}
      {validateOpen ? (
        <ValidateFormDialog
          path={path}
          columns={columns}
          onClose={() => setValidateOpen(false)}
        />
      ) : null}
      {gateOpen ? (
        <GateDialog path={path} columns={columns} onClose={() => setGateOpen(false)} />
      ) : null}
      {snapshotOpen ? (
        <SnapshotCompareDialog
          path={path}
          where={query.where}
          order={query.order}
          mode={filterMode === "any" ? "any" : "all"}
          onClose={() => setSnapshotOpen(false)}
        />
      ) : null}
      {pivotOpen ? (
        <PivotDialog path={path} columns={columns} onClose={() => setPivotOpen(false)} />
      ) : null}
      {sortOpen ? (
        <SortDialog
          columns={columns}
          order={query.order}
          onApply={(order) => {
            setOrderDraft(order);
            setSort(sortFromOrder(order));
            setQuery({ where: joinClauses(clauses), order });
          }}
          onClose={() => setSortOpen(false)}
        />
      ) : null}

      <footer className="table-footer" aria-label="状态栏">
        {freshness(ageTick - loadedAt) ? (
          <span
            className="cell-status data-age"
            title="这张表的数据是何时取回来的；不会自动更新——看到时间就按「再看一遍」"
          >
            <span className="cell-status-field">{freshness(ageTick - loadedAt)?.sentence}</span>
            {/* 新概念必须配一个能按的东西：句子说「点旁边的『再看一遍』」，这里就是那个按钮。 */}
            {/* 必须走 reloadSheet：只调 refreshMeta 会刷新元数据、格子仍来自缓存，
                而年龄行又归零——那等于「说数据是新的，其实还是旧的」（README 里那句「看到就按」的另一半）。 */}
            <button className="link-button" onClick={() => reloadSheet(true)} disabled={state === "loading"}>
              再看一遍
            </button>
          </span>
        ) : null}
        {showsPageLines ? (
          <span className="cell-status" title="分页预览">
            <span className="cell-status-field">
              {pageSummary(total, columns.length, pageSetup, 1)}
            </span>
          </span>
        ) : null}
        {query.where || query.order ? (
          <span className="cell-status filter-status" title="当前筛选与排序（在表格工具抽屉里修改）">
            <span className="cell-status-field">
              {query.where
                ? clauses.length > 0
                  ? `筛选已生效：${clauses.length} 个条件`
                  : "筛选已生效"
                : ""}
              {query.where && query.order ? " · " : ""}
              {query.order ? `排序 ${query.order.split(",").filter(Boolean).length} 个键` : ""}
            </span>
            <button className="link-button" onClick={() => setToolsOpen(true)}>
              查看 / 修改
            </button>
            <button className="link-button" onClick={clearQuery} disabled={busy}>
              清除
            </button>
          </span>
        ) : null}
        {exporting ? (
          <span className="cell-status" title="导出进行中">
            <span className="cell-status-field">{exporting}</span>
          </span>
        ) : null}
        {exportDone ? (
          <span className="cell-status" title={`点击复制：${exportCommand}`}>
            <button className="link-button" onClick={() => void copyExportCommand()}>
              {exportDone}
            </button>
          </span>
        ) : null}
        {activity.length > 0 ? (
          <span className="cell-status activity-hint" title={activitySummary(activity, 3)}>
            <span className="cell-status-field">最近：{activity[0].detail}</span>
            {/* A filter you just ran is one click away from being the view again. */}
            {canReplay(activity[0], path).ok ? (
              <button
                className="link-button"
                title={`${canReplay(activity[0], path).why || replayDetail(activity[0])}`}
                onClick={() => {
                  const payload = activity[0].replay;
                  if (!payload) return;
                  if (sameView(payload, { where: query.where, order: query.order })) {
                    setNotice(`已经是这个视图了：${replayDetail(activity[0])}`);
                    return;
                  }
                  setQuery({ where: payload.where, order: payload.order });
                  setSort(sortFromOrder(payload.order));
                  setWhereDraft(payload.where);
                  setOrderDraft(payload.order);
                  setNotice(`已恢复：${replayDetail(activity[0])}`);
                }}
              >
                {replayLabel(activity[0])}
              </button>
            ) : activity[0].replay ? (
              // It has a view but cannot use it here; say why instead of hiding the button.
              <span className="cell-status-field muted">{canReplay(activity[0], path).why}</span>
            ) : null}
          </span>
        ) : null}
        <span className="cell-status" title={rowCountChip(total, matched).title}>
          {rowCountChip(total, matched).clickable ? (
            // The count is a place, not just a number: clicking it goes to the last row, and
            // Home brings you straight back — nothing to undo.
            <button
              className="link-button cell-status-field row-count-button"
              onClick={() => {
                const last = lastRowIndex(total);
                if (last === null) return;
                jumpToRow(String(last + 1));
              }}
            >
              共 {totalExact ? "" : "≥"}
              {total.toLocaleString()} 行
            </button>
          ) : (
            <span className="cell-status-field">
              共 {totalExact ? "" : "≥"}
              {total.toLocaleString()} 行
            </span>
          )}
        </span>
        {activeCell ? (
          <span className="cell-status">
            {statusFields(activeCell).map((field, index) => (
              <span key={index} className="cell-status-field">
                {["地址", "值", "类型"][index]}：{field}
              </span>
            ))}
          </span>
        ) : null}
        {compressionNote(total, rowHeight) ? (
          <span className="cell-status" title={compressionNote(total, rowHeight) ?? undefined}>
            <span className="cell-status-field compressed-note">
              {compressionNote(total, rowHeight)}
            </span>
          </span>
        ) : null}
        {frozenRows > 0 ? (
          <span className="cell-status" title="顶部行已冻结">
            <span className="cell-status-field">{freezeLabel(frozenRows)}</span>
          </span>
        ) : null}
        {cancelCount > 0 ? (
          <span className="cell-status" title={cancelSummary(cancelCount)}>
            <span className="cell-status-field">{cancelSummary(cancelCount)}</span>
          </span>
        ) : null}
        {copyHistory.length > 0 ? (
          <span className="cell-status" title={copyHistoryHint(copyHistory)}>
            <span className="cell-status-field">{copyHistoryHint(copyHistory)}</span>
          </span>
        ) : null}
        {isMultiCell(activeShape) ? (
          <span className="cell-status selection-range">
            {rangeFields(activeShape).map((field) => (
              <span key={field} className="cell-status-field">{field}</span>
            ))}
          </span>
        ) : null}
        <label className="delimiter-pick" title="分隔符没认对时（整张表挤成一列）可以在这里指定">
          分隔符
          <select
            value={delim}
            onChange={(event) => {
              const next = event.target.value;
              setDelim(next as typeof delim);
              saveDelimiter(path, next as typeof delim);
              // Re-reading is the whole point: the grid below must follow immediately.
              setQuery({ ...query });
              void refreshMeta();
            }}
          >
            {DELIMITER_OPTIONS.map((option) => (
              <option key={option.id} value={option.id}>
                {option.id === "auto" && detectedDelimiter
                  ? `自动识别（现为${delimiterLabel(detectedDelimiter)}）`
                  : option.label}
              </option>
            ))}
          </select>
        </label>
        {encodingBadge(sourceEncoding).show ? (
          <span className="encoding-chip" title={encodingBadge(sourceEncoding).hint}>
            编码 {encodingBadge(sourceEncoding).text}
          </span>
        ) : null}
        {summaryLine({
          total,
          columns: columns.length,
          matched,
          where: query.where,
          order: query.order,
          operations: journal?.count ?? 0,
          edited: (journal?.count ?? 0) > 0,
        })}
        {/* The way back out, next to the state that needs it: clearing a sort or a filter
            should not require re-opening the dialog that set it. */}
        {query.where ? (
          <button
            className="link-button state-clear"
            title={`清除筛选${matched !== null ? `（当前 ${matched.toLocaleString()} 行）` : ""}`}
            onClick={clearWhere}
          >
            清除筛选
          </button>
        ) : null}
        {query.order ? (
          <button
            className="link-button state-clear"
            title="清除排序，回到文件顺序"
            onClick={() => setQuery({ ...query, order: "" })}
          >
            清除排序
          </button>
        ) : null}
      </footer>

      {preview ? (
        // The block the user reads before letting a write happen: it used to say
        // "operations 1 · delta 0 · journal +0 bytes · atomic", which is our vocabulary,
        // not theirs. Say what changes, and put the outcome on the button.
        <aside className="preview">
          <h3>预览 · 还没有写入</h3>
          <p>
            {preview.operations === 1 ? "1 处修改" : `${preview.operations} 处修改`} · 共{" "}
            {preview.rows.toLocaleString()} 行 →{" "}
            {preview.rowsAfter.toLocaleString()} 行
            {preview.rowDelta !== 0
              ? `（${preview.rowDelta > 0 ? "+" : ""}${preview.rowDelta}）`
              : "（行数不变）"}{" "}
            · 影响 {preview.affectedRows} 行
          </p>
          <p>
            写入后可用「撤销」还原 · 记录 +{preview.journalBytes} 字节 · 要么全成要么不改
          </p>
          <div className="preview-actions">
            <button
              onClick={() =>
                pendingRange ? void applyRange() : void confirmEdit()
              }
              disabled={busy || !preview.wouldApply}
            >
              确认写入
            </button>
            <button onClick={discardStaged} disabled={busy}>
              取消这次编辑
            </button>
          </div>
        </aside>
      ) : null}

      {journal && journal.operations.length > 0 ? (
        <aside className="journal">
          <h3>改动记录（与命令行共享）</h3>
          <ul>
            {journal.operations
              .slice(-6)
              .reverse()
              .map((op, index) => (
                <li key={`${op.tag}-${index}`}>
                  <span>{op.tag}</span> {op.description}
                </li>
              ))}
          </ul>
        </aside>
      ) : null}
    </section>
  );
}

// One parser for the grid and the rule manager (lib/rulemanager.ts).
function loadRules(path: string): FormatRule[] {
  return rulesFor(loadRuleStore(), path);
}

function saveRules(path: string, rules: FormatRule[]): void {
  saveRuleStore(withRules(loadRuleStore(), path, rules));
}

const NUMBERS_KEY = "csvx.numberformat.v1";

function loadNumbers(path: string): NumberRule[] {
  try {
    const raw = globalThis.localStorage?.getItem(NUMBERS_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object") return [];
    const entry = (parsed as Record<string, unknown>)[path];
    return Array.isArray(entry) ? (entry as NumberRule[]) : [];
  } catch {
    return [];
  }
}

function saveNumbers(path: string, rules: NumberRule[]): void {
  try {
    const raw = globalThis.localStorage?.getItem(NUMBERS_KEY);
    const parsed: Record<string, NumberRule[]> =
      raw ? ((JSON.parse(raw) as Record<string, NumberRule[]>) ?? {}) : {};
    parsed[path] = rules;
    globalThis.localStorage?.setItem(NUMBERS_KEY, JSON.stringify(parsed));
  } catch {
    // Blocked storage must not break the grid.
  }
}

const VIEW_STORE: ViewStore = loadStore();

function saveViewStore(store: ViewStore): void {
  // Mirror the whole store, not just the entries being written: a sheet whose view was
  // forgotten on close must not survive in this cache.
  for (const sheet of Object.keys(VIEW_STORE)) delete VIEW_STORE[sheet];
  for (const [sheet, view] of Object.entries(store)) VIEW_STORE[sheet] = view;
  try {
    globalThis.localStorage?.setItem("csvx.view.v1", JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}

function loadOrderMap(): Record<string, string[]> {
  try {
    const raw = globalThis.localStorage?.getItem(COLUMN_ORDER_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const map: Record<string, string[]> = {};
    for (const [sheet, list] of Object.entries(parsed as Record<string, unknown>)) {
      if (Array.isArray(list)) map[sheet] = list.filter((item): item is string => typeof item === "string");
    }
    return map;
  } catch {
    return {};
  }
}

function saveOrderMap(map: Record<string, string[]>): void {
  try {
    globalThis.localStorage?.setItem(COLUMN_ORDER_KEY, JSON.stringify(map));
  } catch {
    // Blocked storage must not break the grid.
  }
}

function loadOrder(path: string): string[] {
  return loadOrderMap()[path] ?? [];
}
