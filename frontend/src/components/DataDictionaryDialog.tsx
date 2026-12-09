import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { dictionaryEntries, dictionarySummary, filterDictionary } from "../lib/dictionary";
import type { SampledColumn, SchemaColumn } from "../lib/api";
import { buildDictionaryCsv, dictCsvName } from "../lib/dictcsv";

interface Props {
  path: string;
  schema: readonly SchemaColumn[];
  sampled: readonly SampledColumn[];
  notes: Record<string, string>;
  onClose: () => void;
}

// One screen per sheet: column, type, sampled counts and frequent values. Uses
// only /schema and /stats data already in memory; no new request.
export function DataDictionaryDialog({ path, schema, sampled, notes, onClose }: Props) {
  const [query, setQuery] = useState("");
  const entries = filterDictionary(dictionaryEntries(schema, sampled), query);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog dictionary-dialog" role="dialog" aria-modal="true" aria-labelledby="data-dictionary-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="data-dictionary-dialog-title">数据字典</h2>
        <label>
          搜索列名、类型或示例值
          <input value={query} onChange={(event) => setQuery(event.target.value)} />
        </label>
        <p className="hint">{dictionarySummary(dictionaryEntries(schema, sampled))}（样例统计来自 /stats）</p>
        <div className="dictionary-table">
          <table>
            <thead>
              <tr>
                <th>列</th>
                <th>类型</th>
                <th>空值</th>
                <th>去重</th>
                <th>采样</th>
                <th>常见值</th>
                <th>说明</th>
              </tr>
            </thead>
            <tbody>
              {entries.map((entry) => (
                <tr key={entry.name}>
                  <td>{entry.name}</td>
                  <td>{entry.kind}</td>
                  <td>{entry.empty}</td>
                  <td>{entry.distinct}</td>
                  <td>{entry.sampled}</td>
                  <td>{entry.tops.join(" · ") || "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="clean-actions">
          <button
            onClick={() => {
              const all = dictionaryEntries(schema, sampled);
              const blob = new Blob([buildDictionaryCsv(all, notes)], { type: "text/csv;charset=utf-8" });
              const href = URL.createObjectURL(blob);
              const anchor = document.createElement("a");
              anchor.href = href;
              anchor.download = dictCsvName(path);
              anchor.click();
              setTimeout(() => URL.revokeObjectURL(href), 1000);
            }}
          >
            导出 CSV（{dictionaryEntries(schema, sampled).length} 列）
          </button>
          <button onClick={onClose}>关闭</button>
        </div>
      </section>
    </div>
  );
}
