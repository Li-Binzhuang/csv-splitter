import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { exportUrl, reportUrl } from "../lib/api";
import { buildZip, bundleName, viewManifest, type ZipEntry } from "../lib/zipexport";
import { formatError } from "../lib/errors";

interface Props {
  path: string;
  where: string;
  order: string;
  columns: string[];
  windowRows: number;
  onClose: () => void;
}

// One download containing the current view: exported CSV, a markdown summary,
// a manifest and a short readme. All bytes come from /export and /report.
export function ExportBundleDialog({ path, where, order, columns, windowRows, onClose }: Props) {
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  const run = async () => {
    setBusy(true);
    setError("");
    setStatus("导出数据与报表…");
    try {
      const csvUrl = exportUrl(path, {
        where: where || undefined,
        order: order || undefined,
        columns: columns.join(",") || undefined,
      });
      const csvResponse = await fetch(csvUrl);
      if (!csvResponse.ok) throw new Error((await csvResponse.text()).slice(0, 200) || `export ${csvResponse.status}`);
      const csv = new Uint8Array(await csvResponse.arrayBuffer());
      const dataRows = csv.length === 0 ? 0 : new TextDecoder().decode(csv).trimEnd().split("\n").length - 1;

      const reportResponse = await fetch(reportUrl(path, { specText: "summary", format: "md", title: "视图快照" }));
      if (!reportResponse.ok) throw new Error((await reportResponse.text()).slice(0, 200) || `report ${reportResponse.status}`);
      const report = await reportResponse.text();

      const manifest = viewManifest({ path, where, order, columns, rows: dataRows });
      const readme = [
        "csvx 视图包",
        `文件：${path}`,
        `导出数据：data.csv（${dataRows} 行，${columns.length} 列）`,
        `筛选：${where || "无"}`,
        `排序：${order || "无"}`,
        `报表：report.md（后端 /report 生成）`,
        "说明：原始文件未修改；数据来自后端导出，前端只打包。",
      ].join("\n");

      const entries: ZipEntry[] = [
        { name: "data.csv", data: csv },
        { name: "report.md", data: new TextEncoder().encode(report) },
        { name: "manifest.json", data: new TextEncoder().encode(manifest) },
        { name: "README.txt", data: new TextEncoder().encode(readme) },
      ];
      const bytes = buildZip(entries);
      const blob = new Blob([bytes as unknown as BlobPart], { type: "application/zip" });
      const href = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      anchor.href = href;
      anchor.download = bundleName(path);
      anchor.click();
      setTimeout(() => URL.revokeObjectURL(href), 1000);
      setStatus(`已导出 ${dataRows} 行、${columns.length} 列 · ${bytes.length.toLocaleString()} 字节`);
    } catch (problem) {
      setError(formatError(problem));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog bundle-dialog" role="dialog" aria-modal="true" aria-labelledby="export-bundle-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <h2 id="export-bundle-dialog-title">导出视图 ZIP</h2>
        <p className="hint">
          当前视图 {windowRows.toLocaleString()} 行 · {columns.length} 列；
          {where ? `筛选 ${where}` : "无筛选"}；{order ? `排序 ${order}` : "无排序"}
        </p>
        <p className="hint">ZIP 内含 data.csv、report.md、manifest.json、README.txt；原始文件不变。</p>
        {status ? <p className="hint">{status}</p> : null}
        {error ? <div className="error">{error}</div> : null}
        <div className="clean-actions">
          <button onClick={onClose}>取消</button>
          <button className="primary" disabled={busy} onClick={() => void run()}>
            导出 ZIP
          </button>
        </div>
      </section>
    </div>
  );
}
