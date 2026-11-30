// Standalone HTML for printing a report to PDF. The browser owns pagination;
// this only wraps the backend-rendered body with a title and page margins.

export function reportPdfName(path: string): string {
  const stem = (path.split("/").pop() ?? "report").replace(/\.[^.]+$/, "") || "report";
  return `${stem}-report.pdf`;
}

export function wrapReportHtml(body: string, title: string): string {
  const safeTitle = title.trim() || "csvx 报表";
  return [
    "<!doctype html>",
    '<html lang="zh-CN">',
    "<head>",
    '<meta charset="utf-8">',
    `<title>${escapeHtml(safeTitle)}</title>`,
    "<style>",
    "  @page { size: A4 portrait; margin: 16mm; }",
    "  body { font: 13px/1.55 -apple-system, 'Segoe UI', sans-serif; color: #222; }",
    "  h1 { font-size: 20px; margin: 0 0 12px; }",
    "  h2 { font-size: 15px; margin: 18px 0 6px; }",
    "  table { border-collapse: collapse; width: 100%; }",
    "  th, td { border: 1px solid #ccc; padding: 4px 6px; text-align: left; }",
    "  .report-title { border-bottom: 2px solid #333; padding-bottom: 6px; margin-bottom: 12px; }",
    "</style>",
    "</head>",
    "<body>",
    `<div class="report-title"><h1>${escapeHtml(safeTitle)}</h1></div>`,
    body,
    "</body>",
    "</html>",
  ].join("\n");
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

export function printReport(body: string, title: string): void {
  const html = wrapReportHtml(body, title);
  const frame = document.createElement("iframe");
  frame.style.position = "fixed";
  frame.style.right = "0";
  frame.style.bottom = "0";
  frame.style.width = "1px";
  frame.style.height = "1px";
  frame.style.opacity = "0";
  document.body.appendChild(frame);
  const doc = frame.contentDocument;
  if (!doc) {
    frame.remove();
    throw new Error("无法创建打印视图");
  }
  doc.open();
  doc.write(html);
  doc.close();
  const cleanup = () => setTimeout(() => frame.remove(), 100);
  frame.contentWindow?.addEventListener("afterprint", cleanup, { once: true });
  setTimeout(() => {
    frame.contentWindow?.focus();
    frame.contentWindow?.print();
  }, 150);
}
