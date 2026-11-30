import { SHORTCUTS } from "../lib/shortcuts";

// A modal list of the table bindings. It renders the same constant the table's
// handlers are written against, so the help cannot drift from the behaviour.
export function HelpOverlay({ onClose }: { onClose: () => void }) {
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
        <table className="book-table">
          <tbody>
            {SHORTCUTS.map((shortcut) => (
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
