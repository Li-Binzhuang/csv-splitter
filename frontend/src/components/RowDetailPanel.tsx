import { copyableRow, detailSummary, type DetailField } from "../lib/rowdetail";

interface Props {
  rowNumber: number;
  fields: DetailField[];
  notes: string;
  onClose: () => void;
  onCopy: (text: string) => void;
}

// A narrow drawer for one row: every visible column, top to bottom, so a wide
// sheet can be read without scrolling sideways.
export function RowDetailPanel({ rowNumber, fields, notes, onClose, onCopy }: Props) {
  return (
    <aside className="row-detail" aria-label="row detail">
      <header className="section-head">
        <h2>{detailSummary(rowNumber, fields)}</h2>
        <button className="link-button" onClick={onClose}>
          close
        </button>
      </header>
      {notes ? <p className="hint">{notes}</p> : null}
      <div className="row-detail-fields">
        {fields.map((field) => (
          <div key={field.column} className="row-detail-field">
            <span className="row-detail-name">{field.column}</span>
            <span className="row-detail-value">{field.value === "" ? "—" : field.value}</span>
          </div>
        ))}
      </div>
      <footer className="dialog-actions">
        <button onClick={() => onCopy(copyableRow(fields))}>复制整行（TSV）</button>
      </footer>
    </aside>
  );
}
