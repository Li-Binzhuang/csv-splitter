// Report preview metadata: the backend returns the body; the browser only
// counts its lines and labels the preview. No report content is recomputed.

export function previewLineCount(body: string): number {
  if (body === "") return 0;
  return body.split(/\r?\n/).length;
}

export function previewSummary(title: string, lines: number): string {
  return `预览 ${title || "报表"} · ${lines} 行`;
}

export function templatePreviewLabel(name: string, lines: number): string {
  return `模板 ${name} 预览 ${lines} 行`;
}
