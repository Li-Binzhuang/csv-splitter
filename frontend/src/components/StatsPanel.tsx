import { useEffect, useRef, useState } from "react";
import { sideScrollHint } from "../lib/scrollcue";
// `rows` 在本组件里是「列概况的行」，会遮住 API 的同名函数，所以采样入口换个名字。
import {
  analyze,
  rows as fetchRows,
  schema,
  sheet,
  stats,
  type StatsResponse,
  type SampledStatsResponse,
} from "../lib/api";
import {
  distinctLabel,
  emptyLabel,
  filterColumns,
  kindLabel,
  topLabel,
  type ColumnRow,
} from "../lib/columnview";
import { formatNumber } from "../lib/stats";
import { formatError } from "../lib/errors";
import { CollapsibleSection } from "./CollapsibleSection";
import { healthCoverageNote, healthFindings, locateClause, locateTitle, raggedSamplingNote } from "../lib/health";
import { numberTextColumns, type NumberTextColumn } from "../lib/numbertext";
import { variantColumns, type VariantColumn } from "../lib/variants";
import { healthReport, healthReportCopied } from "../lib/healthreport";
import { canFilterEmpty, emptyActionLabel, emptyOpFor, sortOpFor } from "../lib/statsactions";
import {
  nextSort,
  sortMarker,
  sortRows,
  uniqueRateText,
  type OverviewSort,
} from "../lib/overviewsort";
import { applyOverviewFilter, filterLabel, NO_FILTER, type OverviewFilter } from "../lib/overviewfilter";
import { isDefaultOverview, resetLabel, resetOverview } from "../lib/overviewreset";
import { copyTopLabel, topCopyText } from "../lib/statscopy";
import {
  emptyColumnsCopyLabel,
  emptyColumnsCopyText,
  emptyCopyLabel,
  emptyCopyText,
  nonEmptyCopyLabel,
  nonEmptyCopyText,
  shareText,
} from "../lib/emptycopy";
import { samplingCopyText, samplingLabel, samplingText } from "../lib/samplesize";
import { distributionLabel, distributionText, typeDistribution } from "../lib/typedistribution";
import {
  constantColumnsCopyLabel,
  constantColumnsCopyText,
  uniqueColumnsCopyLabel,
  uniqueColumnsCopyText,
} from "../lib/uniquecolumns";
import { columnNamesCopyLabel, columnNamesText } from "../lib/overviewcopy";
import { overviewCsv, overviewCsvName } from "../lib/overviewcsv";
import { emptyRatesLabel, emptyRatesText, uniqueRatesLabel, uniqueRatesText } from "../lib/overviewrates";

interface Props {
  path: string;
  onAction?: (id: string, column: string) => void;
}

// The column overview page: every column's kind, empty count, distinct count and
// top values. The default view is `/stats` (sampled, instant); "full profile"
// asks `/analyze` for exact numbers and numeric stats. Both come from the backend.
export function StatsPanel({ path, onAction }: Props) {
  const [rows, setRows] = useState<ColumnRow[]>([]);
  // A 933px table in a 399px drawer box would be a hidden scroll; say it out loud.
  const gridWrap = useRef<HTMLDivElement | null>(null);
  const [gridHint, setGridHint] = useState("");
  const readGridWrap = () => {
    const box = gridWrap.current;
    if (!box) return;
    setGridHint(sideScrollHint(box.scrollLeft, box.clientWidth, box.scrollWidth));
  };
  // Widths change when the drawer opens or the window resizes; measure after paint too.
  useEffect(() => {
    readGridWrap();
    const onResize = () => readGridWrap();
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  });


  const [totalRows, setTotalRows] = useState(0);
  const [sheetRows, setSheetRows] = useState(0);
  const [exact, setExact] = useState<StatsResponse | null>(null);
  const [sampled, setSampled] = useState<SampledStatsResponse | null>(null);
  // 体检需要的 `ragged` 只有完整档案（`/analyze`）给。小表顺手取一次，大表不自动全扫——扫描成本与 5M 行不成比例。
  const [healthProfile, setHealthProfile] = useState<StatsResponse | null>(null);
  const [numberText, setNumberText] = useState<NumberTextColumn[]>([]);
  const [variants, setVariants] = useState<VariantColumn[]>([]);
  const [copyHint, setCopyHint] = useState("");
  const hintTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [sort, setSort] = useState<OverviewSort | null>(null);
  const [filter, setFilter] = useState<OverviewFilter>(NO_FILTER);

  useEffect(() => {
    let alive = true;
    setRows([]);
    setExact(null);
    setError("");
    Promise.all([schema(path), stats(path, 50_000), sheet(path)])
      .then(([schemaMeta, sampled, sheetMeta]: [Awaited<ReturnType<typeof schema>>, SampledStatsResponse, Awaited<ReturnType<typeof sheet>>]) => {
        if (!alive) return;
        const kinds = new Map(schemaMeta.columns.map((column) => [column.name, column.kind ?? ""]));
        const next = sampled.columns.map((column) => ({
          name: column.name,
          kind: kinds.get(column.name) ?? "",
          empty: column.empty,
          distinct: column.unique,
          sampled: column.sampled,
          exact: false,
          top: column.top,
        }));
        setSampled(sampled);
        setRows(next);
        setHealthProfile(null);
        setNumberText([]);
        setVariants([]);
        setTotalRows(sampled.columns[0]?.sampled ?? 0);
        // One background pass for the structural question, but only when the sheet is small enough that it is cheap.
        const rowsHint = sheetMeta.rows ?? 0;
        if (rowsHint > 0 && rowsHint <= 200_000) {
          void analyze(path)
            .then(async (full) => {
              if (!alive) return;
              setHealthProfile(full);
              // 「像数字的文本」只能看格子，所以取一小段样本（不是全表）：体检要的是「这一列有没有这种写法」，
              // 不是精确计数——抽样行数会写在句子里，读者能自己判断可信度。
              try {
                const sample = await fetchRows({ path, start: 0, count: 200 });
                if (!alive) return;
                setNumberText(numberTextColumns(sample.columns, sample.rows));
                // 同一批样本还能判「同一件事被写成几种写法」——不需要再取一次。
                setVariants(variantColumns(sample.columns, sample.rows));
              } catch {
                /* 取不到样本时少一句，不报错 */
              }
            })
            .catch(() => {
              /* 大文件或读取失败时保持采样结果：体检少一行，界面不报错 */
            });
        }
        setSheetRows(sheetMeta.rows);
      })
      .catch((problem) => {
        if (alive) setError(formatError(problem));
      });
    return () => {
      alive = false;
    };
  }, [path]);

  const loadExact = async () => {
    setBusy(true);
    setError("");
    try {
      const full = await analyze(path);
      setExact(full);
      setRows((current) =>
        current.map((row) => {
          const profile = full.columns.find((column) => column.name === row.name);
          if (!profile) return row;
          return {
            ...row,
            empty: profile.empty,
            distinct: profile.distinct,
            sampled: profile.rows,
            exact: true,
            truncated: profile.distinctTruncated,
            top: profile.top,
          };
        }),
      );
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  /**
   * 复制一律走这里。原来这七处只调 `writeText` 就完事——点完毫无动静，用户不确定到底复制了没有，
   * 和「统计某一列」那种静默无反应是同一类毛病。
   */
  const showHint = (hint: string) => {
    setCopyHint(hint);
    if (hintTimer.current) clearTimeout(hintTimer.current);
    hintTimer.current = setTimeout(() => setCopyHint(""), 4000);
  };

  const copyWithHint = (text: string, hint: string) => {
    void navigator.clipboard?.writeText(text);
    showHint(hint);
  };

  const shown = sortRows(applyOverviewFilter(filterColumns(rows, query), filter), sort);
  // 「这张表哪里有问题？」是读者真正会问的问题，而「过不过阈值」是另一件事：这里只把已有数字整理成几句人话。
  // `/analyze` 才带 `ragged`（`/stats` 的采样档案没有这个字段），所以有完整档案时用它，没有时退回采样结果并说明。
  const findings = healthFindings(
    (exact?.columns ?? healthProfile?.columns ?? sampled?.columns ?? []).map((column) => {
      // 两个接口形状不同：`/analyze` 有 rows/ragged/distinct，`/stats` 有 sampled/unique。统一成 `ColumnProfile`。
      const anyColumn = column as unknown as Record<string, unknown>;
      const rows = Number(anyColumn.rows ?? anyColumn.sampled ?? 0);
      const distinct = Number(anyColumn.distinct ?? anyColumn.unique ?? 0);
      return {
        name: column.name,
        rows,
        ragged: Number(anyColumn.ragged ?? 0),
        empty: column.empty,
        nonEmpty: Math.max(0, rows - column.empty),
        distinct,
        numeric: null,
        top: column.top,
      };
    }),
    numberText,
    variants,
  );

  // 采样视图没查过「列数不齐」，这句话必须出现，否则「没提到」会被读成「没问题」。
  const raggedNote = raggedSamplingNote(exact !== null, totalRows);
  const coverage = findings.length > 0 ? healthCoverageNote() : null;

  return (
    <CollapsibleSection id="stats" title="列概况" className="stats-panel">
      {findings.length > 0 ? (
        <div className="health-findings" role="status">
          <span className="health-head">这张表有 {findings.length} 处需要看一眼</span>
          <ul>
            {findings.map((finding) => (
              <li key={finding.kind} data-health={finding.kind}>
                {locateClause(finding) ? (
                  <button
                    className="link-button"
                    title={locateTitle(finding)}
                    onClick={() => {
                      // 点进去 = 在表格里只看这些行：用菜单同款的筛选子句，不写表达式。
                      const clause = locateClause(finding);
                      if (clause) onAction?.("filter-clause", clause);
                    }}
                  >
                    {finding.line}
                  </button>
                ) : (
                  // 点不了的那几句渲染成文字而不是按钮：一个点了没反应的按钮，比没有按钮更糟。
                  <span className="health-line" title={locateTitle(finding)}>
                    {finding.line}
                  </span>
                )}
              </li>
            ))}
          </ul>
          {coverage ? (
            // 只列查到的东西会被读成「其余都没问题」；这句必须和发现一起出现。
            <p className="hint health-coverage" title="这两类要修在读取层，体检层目前做不到">
              {coverage}
            </p>
          ) : null}
          <button
            className="button-link health-copy"
            onClick={() => {
              // 体检是给自己看的；要跟同事说清楚，就得有一段能直接粘的话。
              copyWithHint(
                healthReport({ sheet: path, rows: totalRows, findings, exact: exact !== null }),
                healthReportCopied(findings.length, path),
              );
            }}
          >
            复制这段结论
          </button>

        </div>
      ) : null}
      {raggedNote ? (
        <p className="health-note" data-health="ragged-unchecked">
          {raggedNote}
        </p>
      ) : null}
      <div className="report-controls">
        <input
          value={query}
          placeholder="查找列"
          onChange={(event) => setQuery(event.target.value)}
          size={14}
        />
        <button
          className={filter.emptyOnly ? "chip active" : "chip"}
          onClick={() => setFilter((current) => ({ ...current, emptyOnly: !current.emptyOnly }))}
        >
          有空值
        </button>
        <button
          className={filter.lowDistinct ? "chip active" : "chip"}
          onClick={() =>
            setFilter((current) => ({
              ...current,
              lowDistinct: !current.lowDistinct,
              highDistinct: false,
            }))
          }
        >
          低唯一
        </button>
        <button
          className={filter.hasDuplicates ? "chip active" : "chip"}
          onClick={() =>
            setFilter((current) => ({ ...current, hasDuplicates: !current.hasDuplicates }))
          }
        >
          有重复值
        </button>
        <button
          className={filter.constant ? "chip active" : "chip"}
          onClick={() => setFilter((current) => ({ ...current, constant: !current.constant }))}
        >
          常量列
        </button>
        <button
          className={filter.mostlyEmpty ? "chip active" : "chip"}
          onClick={() => setFilter((current) => ({ ...current, mostlyEmpty: !current.mostlyEmpty }))}
        >
          几乎为空
        </button>
        <button
          className={filter.highDistinct ? "chip active" : "chip"}
          onClick={() =>
            setFilter((current) => ({
              ...current,
              highDistinct: !current.highDistinct,
              lowDistinct: false,
            }))
          }
        >
          高唯一
        </button>
        <button
          className={filter.numericOnly ? "chip active" : "chip"}
          onClick={() => setFilter((current) => ({ ...current, numericOnly: !current.numericOnly }))}
        >
          数值列
        </button>
        {isDefaultOverview({ sort, filter }) ? null : (
          <button
            className="button-link"
            onClick={() => {
              const reset = resetOverview();
              setSort(reset.sort);
              setFilter(reset.filter);
              setQuery("");
            }}
          >
            {resetLabel({ sort, filter })}
          </button>
        )}
        <button
          className="button-link"
          onClick={() => {
            copyWithHint(uniqueRatesText(shown), `已复制 ${shown.length} 个列的不同值个数与占比`);
          }}
          title="复制每个可见列的不同值个数与占比"
        >
          {uniqueRatesLabel(shown.length)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            copyWithHint(constantColumnsCopyText(rows), `已复制只有一个取值的列（${rows.length} 列中）`);
          }}
          title="复制样本里只有一个取值的列"
        >
          {constantColumnsCopyLabel(rows)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            copyWithHint(emptyRatesText(shown), `已复制 ${shown.length} 个列的空值个数与占比`);
          }}
          title="复制每个可见列的空值个数与占比"
        >
          {emptyRatesLabel(shown.length)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            const blob = new Blob([overviewCsv(shown)], { type: "text/csv;charset=utf-8" });
            const url = URL.createObjectURL(blob);
            const anchor = document.createElement("a");
            anchor.href = url;
            const name = overviewCsvName(path);
            anchor.download = name;
            anchor.click();
            URL.revokeObjectURL(url);
            // 下载同样是「做完了一件事」，也该有一句回执。而且要说清**去哪了**：这个按钮走的是浏览器下载，
            // 不像 csvx 的其他导出那样写进服务目录——不说清，用户会去文件夹里找一个不存在的文件。
            showHint(`已导出「${name}」到浏览器下载目录（没有写进服务目录）`);
          }}
          title="把可见的概况表交给浏览器下载（写到你的下载目录，不改动服务目录里的任何文件）"
        >
          导出概览 CSV
        </button>
        <button
          className="button-link"
          onClick={() => {
            copyWithHint(columnNamesText(shown), `已复制 ${shown.length} 个可见列名`);
          }}
          title="按当前顺序复制可见列名"
        >
          {columnNamesCopyLabel(shown.length)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            copyWithHint(uniqueColumnsCopyText(rows), "已复制有多个不同取值的列");
          }}
          title="复制有多个不同取值的列"
        >
          {uniqueColumnsCopyLabel(rows)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            copyWithHint(emptyColumnsCopyText(rows), "已复制有空单元格的列");
          }}
          title="复制有空单元格的列"
        >
          {emptyColumnsCopyLabel(rows)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            copyWithHint(nonEmptyCopyText(rows), "已复制没有空值的列");
          }}
          title="复制样本里没有空值的列"
        >
          {nonEmptyCopyLabel(rows)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            const groups = typeDistribution(rows);
            copyWithHint(distributionText(groups), "已复制各类型列的计数");
          }}
          title="复制数值/文本/日期列的计数"
        >
          {distributionLabel(rows.length)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            copyWithHint(samplingCopyText(sheetRows, totalRows, exact !== null), "已复制行数与样本大小");
          }}
          title="复制行数/样本大小"
        >
          {samplingLabel(exact !== null)}
        </button>
        <button onClick={() => void loadExact()} disabled={busy || exact !== null}>
          {exact ? "已载入精确统计" : busy ? "正在统计…" : "精确统计全表"}
        </button>
        <span className="matched">
          {shown.length} / {rows.length} 列
          {exact ? " · 精确" : " · 抽样"}
          {" · "}
          {filterLabel(filter)}
          {" · "}
          {samplingText(sheetRows, totalRows, exact !== null)}
        </span>
        {copyHint ? <span className="hint copy-hint" role="status">{copyHint}</span> : null}
      </div>
      {error ? <div className="error">{error}</div> : null}

      {shown.length > 0 ? (
        <div className="mini-grid-wrap" ref={gridWrap} onScroll={readGridWrap}>
          {gridHint ? <p className="hint mini-grid-hint">{gridHint}</p> : null}
          <table className="mini-grid column-overview">
            <thead>
              <tr>
                <th>
                  <button className="button-link" onClick={() => setSort((current) => nextSort(current, "name"))}>
                    column{sortMarker(sort, "name")}
                  </button>
                </th>
                <th>kind</th>
                <th>
                  <button className="button-link" onClick={() => setSort((current) => nextSort(current, "empty"))}>
                    empty{sortMarker(sort, "empty")}
                  </button>
                </th>
                <th>
                  <button className="button-link" onClick={() => setSort((current) => nextSort(current, "emptyRate"))}>
                    empty %{sortMarker(sort, "emptyRate")}
                  </button>
                </th>
                <th>
                  <button className="button-link" onClick={() => setSort((current) => nextSort(current, "uniqueRate"))}>
                    unique %{sortMarker(sort, "uniqueRate")}
                  </button>
                </th>
                <th>
                  <button className="button-link" onClick={() => setSort((current) => nextSort(current, "distinct"))}>
                    distinct{sortMarker(sort, "distinct")}
                  </button>
                </th>
                <th>最常见取值</th>
                <th>numeric</th>
                <th>actions</th>
              </tr>
            </thead>
            <tbody>
              {shown.map((row) => {
                const profile = exact?.columns.find((column) => column.name === row.name);
                return (
                  <tr key={row.name}>
                    <th>{row.name}</th>
                    <td>
                      <span className={`kind kind-${kindLabel(row.kind)}`}>{kindLabel(row.kind)}</span>
                    </td>
                    <td>{emptyLabel(row, totalRows)}</td>
                    <td>{shareText(row.empty, row.sampled)}</td>
                    <td>{uniqueRateText(row)}</td>
                    <td>{distinctLabel(row)}</td>
                    <td className="top-values">{topLabel(row)}</td>
                    <td>
                      {profile?.numeric ? (
                        <span title={`sum ${profile.numeric.sum}`}>
                          {formatNumber(profile.numeric.min)} … {formatNumber(profile.numeric.mean)} …{" "}
                          {formatNumber(profile.numeric.max)}
                        </span>
                      ) : (
                        "—"
                      )}
                    </td>
                    <td className="row-actions">
                      <button
                        className="button-link"
                        disabled={!canFilterEmpty(row)}
                        onClick={() => {
                          const op = emptyOpFor(row);
                          if (op) onAction?.("filter-clause", op);
                        }}
                        title="只看这一列为空的行"
                      >
                        {emptyActionLabel(row)}
                      </button>
                      <button
                        className="button-link"
                        onClick={() => onAction?.("sort-clause", sortOpFor(row.name))}
                        title="按这一列升序排列"
                      >
                        升序
                      </button>
                      <button
                        className="button-link"
                        onClick={() => {
                          copyWithHint(emptyCopyText(row, totalRows), `已复制「${row.name}」的空值个数与占比`);
                        }}
                        title="复制空值个数与占比"
                      >
                        {emptyCopyLabel(row)}
                      </button>
                      <button
                        className="button-link"
                        disabled={row.top.length === 0}
                        onClick={() => {
                          const text = topCopyText(row);
                          if (text !== "") copyWithHint(text, `已复制「${row.name}」的常见取值`);
                        }}
                        title="复制抽样得到的常见取值（值<TAB>行数）"
                      >
                        {copyTopLabel(row)}
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      ) : (
        <p className="hint">后端抽样前几行之后，这里才会出现列信息。</p>
      )}
      <p className="hint">
        类型、空值、去重数来自后端抽样；点「精确统计全表」会扫每一行，补上精确的去重数与最小值/平均值/最大值。
      </p>
    </CollapsibleSection>
  );
}
