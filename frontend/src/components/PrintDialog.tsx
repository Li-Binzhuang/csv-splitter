import { pageCount, printSummary, printTitle } from "../lib/printview";

interface Props {
  path: string;
  where: string;
  order: string;
  visible: number;
  onClose: () => void;
}

// Browser print of the window on screen. The grid is virtualised, so this prints
// the rendered rows, not the whole file — the copy says that plainly.
export function PrintDialog({ path, where, order, visible, onClose }: Props) {
  const summary = printSummary({ path, where, order, visible });
  const pages = pageCount(visible);

  return (
    <div className="dialog-backdrop" onClick={onClose}>
      <section className="dialog" onClick={(event) => event.stopPropagation()}>
        <header className="section-head">
          <h2>print preview</h2>
          <button className="link-button" onClick={onClose}>
            close
          </button>
        </header>

        <p className="hint">{summary}</p>
        <p className="hint">
          {pages === 0 ? "窗口为空，没有可打印的行" : `预计 ${pages} 页（按每页 40 行估算）`}
        </p>

        <div className="print-preview-box">
          <span className="print-title">{printTitle(path)}</span>
          <span className="print-line">{summary}</span>
          <span className="print-line">表格按当前列宽与颜色打印；工具栏、抽屉与菜单不会出现在纸上。</span>
        </div>

        <p className="hint">
          打印只针对窗口内的行；需要整表请先用「转换…」导出 CSV/PDF 之外的格式。
        </p>

        <footer className="dialog-actions">
          <button
            onClick={() => {
              globalThis.print?.();
            }}
            disabled={visible === 0}
          >
            print this window
          </button>
        </footer>
      </section>
    </div>
  );
}
