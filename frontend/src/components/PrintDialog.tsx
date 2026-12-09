import { DialogKeys } from "./DialogKeys";
import { useState } from "react";
import { defaultPrintConfig, normalizePrintConfig, pageCountFor, printSummary, printTitle, type PrintConfig } from "../lib/printview";

interface Props {
  path: string;
  where: string;
  order: string;
  visible: number;
  config: PrintConfig;
  onPrint: (config: PrintConfig) => void;
  onClose: () => void;
}

// Browser print of the window on screen. The grid is virtualised, so this prints
// the rendered rows, not the whole file — the copy says that plainly.
export function PrintDialog({ path, where, order, visible, config, onPrint, onClose }: Props) {
  const [draft, setDraft] = useState<PrintConfig>(() => normalizePrintConfig(config, path));
  const summary = printSummary({ path, where, order, visible });
  const pages = pageCountFor(visible, draft);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" role="dialog" aria-modal="true" aria-labelledby="print-dialog-title" onClick={(event) => event.stopPropagation()}>
        <DialogKeys onClose={onClose} />
        <header className="section-head">
          <h2 id="print-dialog-title">打印预览</h2>
          <button className="link-button" onClick={onClose}>
            关闭
          </button>
        </header>

        <p className="hint">{summary}</p>
        <div className="dialog-grid">
          <label>
            页眉
            <input
              value={draft.header}
              onChange={(event) => setDraft({ ...draft, header: event.target.value })}
              placeholder={defaultPrintConfig(path).header}
            />
          </label>
          <label>
            页脚
            <input
              value={draft.footer}
              onChange={(event) => setDraft({ ...draft, footer: event.target.value })}
              placeholder="例如：csvx 导出"
            />
          </label>
          <label>
            纸张
            <select
              value={draft.pageSize}
              onChange={(event) => setDraft({ ...draft, pageSize: event.target.value as PrintConfig["pageSize"] })}
            >
              <option value="A4">A4</option>
              <option value="Letter">Letter</option>
            </select>
          </label>
          <label>
            方向
            <select
              value={draft.orientation}
              onChange={(event) =>
                setDraft({ ...draft, orientation: event.target.value as PrintConfig["orientation"] })
              }
            >
              <option value="landscape">横向</option>
              <option value="portrait">纵向</option>
            </select>
          </label>
          <label>
            每页行数
            <input
              type="number"
              min={10}
              max={200}
              value={draft.rowsPerPage}
              onChange={(event) => setDraft({ ...draft, rowsPerPage: Number(event.target.value) })}
            />
          </label>
        </div>
        <p className="hint">
          {pages === 0 ? "窗口为空，没有可打印的行" : `预计 ${pages} 页（每页 ${draft.rowsPerPage} 行估算）`}
        </p>

        <div className="print-preview-box">
          <span className="print-title">{draft.header.trim() || printTitle(path)}</span>
          <span className="print-line">{summary}</span>
          {draft.footer.trim() ? <span className="print-line">{draft.footer.trim()}</span> : null}
          <span className="print-line">表格按当前列宽与颜色打印；工具栏、抽屉与菜单不会出现在纸上。</span>
        </div>

        <p className="hint">
          打印只针对窗口内的行；需要整表请先用「转换…」导出 CSV/PDF 之外的格式。
        </p>

        <footer className="dialog-actions">
          <button
            onClick={() => onPrint(normalizePrintConfig(draft, path))}
            disabled={visible === 0}
          >
            打印当前视图
          </button>
        </footer>
      </section>
    </div>
  );
}
