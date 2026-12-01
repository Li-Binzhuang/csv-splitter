import { useState } from "react";
import { SHORTCUTS, filterShortcuts, shortcutSearchLabel } from "../lib/shortcuts";

// A modal list of the table bindings. It renders the same constant the table's
// handlers are written against, so the help cannot drift from the behaviour.
export function HelpOverlay({ onClose }: { onClose: () => void }) {
  const [query, setQuery] = useState("");
  const shown = filterShortcuts(query);
  return (
    <div className="help-backdrop" onClick={onClose}>
      <section
        className="help-sheet"
        onClick={(event) => event.stopPropagation()}
        aria-label="keyboard shortcuts"
      >
        <header className="section-head">
          <h2>keyboard</h2>
          <button className="link-button" onClick={onClose}>
            close (Esc)
          </button>
        </header>
        <label className="hint">
          搜索快捷键
          <input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="例如 paste / Ctrl+Shift" />
        </label>
        <p className="hint">{shortcutSearchLabel(shown.length, SHORTCUTS.length)}</p>
        <table className="book-table">
          <tbody>
            {shown.map((shortcut) => (
              <tr key={shortcut.keys}>
                <td className="help-keys">{shortcut.keys}</td>
                <td>{shortcut.action}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
