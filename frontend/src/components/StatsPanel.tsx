import { useEffect, useState } from "react";
import { analyze, schema, sheet, stats, type StatsResponse, type SampledStatsResponse } from "../lib/api";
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
  const [totalRows, setTotalRows] = useState(0);
  const [sheetRows, setSheetRows] = useState(0);
  const [exact, setExact] = useState<StatsResponse | null>(null);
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
        setRows(next);
        setTotalRows(sampled.columns[0]?.sampled ?? 0);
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

  const shown = sortRows(applyOverviewFilter(filterColumns(rows, query), filter), sort);

  return (
    <CollapsibleSection id="stats" title="column overview" className="stats-panel">
      <div className="report-controls">
        <input
          value={query}
          placeholder="find a column"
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
            void navigator.clipboard?.writeText(uniqueRatesText(shown));
          }}
          title="copy distinct counts and shares for every visible column"
        >
          {uniqueRatesLabel(shown.length)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            void navigator.clipboard?.writeText(constantColumnsCopyText(rows));
          }}
          title="copy columns whose sample has a single value"
        >
          {constantColumnsCopyLabel(rows)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            void navigator.clipboard?.writeText(emptyRatesText(shown));
          }}
          title="copy empty counts and shares for every visible column"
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
            anchor.download = overviewCsvName(path);
            anchor.click();
            URL.revokeObjectURL(url);
          }}
          title="export the visible overview table as csv"
        >
          导出概览 CSV
        </button>
        <button
          className="button-link"
          onClick={() => {
            void navigator.clipboard?.writeText(columnNamesText(shown));
          }}
          title="copy the visible column names in current order"
        >
          {columnNamesCopyLabel(shown.length)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            void navigator.clipboard?.writeText(uniqueColumnsCopyText(rows));
          }}
          title="copy columns with more than one distinct value"
        >
          {uniqueColumnsCopyLabel(rows)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            void navigator.clipboard?.writeText(emptyColumnsCopyText(rows));
          }}
          title="copy columns that have empty cells"
        >
          {emptyColumnsCopyLabel(rows)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            void navigator.clipboard?.writeText(nonEmptyCopyText(rows));
          }}
          title="copy columns with no empty cells in the sample"
        >
          {nonEmptyCopyLabel(rows)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            const groups = typeDistribution(rows);
            void navigator.clipboard?.writeText(distributionText(groups));
          }}
          title="copy the numeric/text/date column counts"
        >
          {distributionLabel(rows.length)}
        </button>
        <button
          className="button-link"
          onClick={() => {
            void navigator.clipboard?.writeText(
              samplingCopyText(sheetRows, totalRows, exact !== null),
            );
          }}
          title="copy the row/sample size"
        >
          {samplingLabel(exact !== null)}
        </button>
        <button onClick={() => void loadExact()} disabled={busy || exact !== null}>
          {exact ? "exact profile loaded" : busy ? "profiling…" : "full profile (exact)"}
        </button>
        <span className="matched">
          {shown.length} / {rows.length} column(s)
          {exact ? " · exact" : " · sampled"}
          {" · "}
          {filterLabel(filter)}
          {" · "}
          {samplingText(sheetRows, totalRows, exact !== null)}
        </span>
      </div>
      {error ? <div className="error">{error}</div> : null}

      {shown.length > 0 ? (
        <div className="mini-grid-wrap">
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
                <th>top values</th>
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
                        title="show only rows where this column is empty"
                      >
                        {emptyActionLabel(row)}
                      </button>
                      <button
                        className="button-link"
                        onClick={() => onAction?.("sort-clause", sortOpFor(row.name))}
                        title="sort this column ascending"
                      >
                        升序
                      </button>
                      <button
                        className="button-link"
                        onClick={() => {
                          void navigator.clipboard?.writeText(emptyCopyText(row, totalRows));
                        }}
                        title="copy empty count and share"
                      >
                        {emptyCopyLabel(row)}
                      </button>
                      <button
                        className="button-link"
                        disabled={row.top.length === 0}
                        onClick={() => {
                          const text = topCopyText(row);
                          if (text !== "") void navigator.clipboard?.writeText(text);
                        }}
                        title="copy the sampled top values as value<TAB>count"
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
        <p className="hint">columns appear after the backend samples the first rows.</p>
      )}
      <p className="hint">
        kind/empty/unique come from the backend sample; “full profile” scans every row and adds exact
        distinct counts and min/mean/max.
      </p>
    </CollapsibleSection>
  );
}
