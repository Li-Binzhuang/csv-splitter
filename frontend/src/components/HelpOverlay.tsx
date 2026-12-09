import { useState } from "react";
import { SHORTCUTS, filterShortcuts, shortcutSearchLabel } from "../lib/shortcuts";
import { filterTips } from "../lib/helptips";
import { GUARD_PATHS } from "../lib/guards";
import { filterRefusalHelp, refusalHelp } from "../lib/errors";
import { matchesHelpQuery } from "../lib/helpfilter";
import { emptyHelpNotice } from "../lib/helpempty";

// A modal list of the table bindings. It renders the same constant the table's
// handlers are written against, so the help cannot drift from the behaviour.
export function HelpOverlay({
  onClose,
  initialQuery = "",
}: {
  onClose: () => void;
  /** An empty table points here with the words that match its own situation. */
  initialQuery?: string;
}) {
  const [query, setQuery] = useState(initialQuery);
  const shown = filterShortcuts(query);
  const tips = filterTips(query);
  const guards = GUARD_PATHS.filter((guard) => matchesHelpQuery([guard.label, guard.cost], query));
  const refusals = filterRefusalHelp(refusalHelp(), query);
  const empty = emptyHelpNotice(shown.length + tips.length + guards.length + refusals.length, 1, query);
  return (
    <div className="help-backdrop" onClick={onClose}>
      <section
        className="help-sheet"
        onClick={(event) => event.stopPropagation()}
        aria-label="键盘快捷键"
      >
        <header className="section-head">
          <h2>键盘快捷键</h2>
          <button className="link-button" onClick={onClose}>
            关闭（Esc）
          </button>
        </header>
        {/* The search decides what the list shows, so it stays put like the title. */}
        <label className="hint help-search">
          搜索快捷键
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="例如 撤销 / Ctrl+Shift"
          />
        </label>
        <div className="help-body">
        {empty ? (
          <p className="hint help-empty" role="status">
            {empty}{" "}
            <button type="button" className="link-button" onClick={() => setQuery("")}>
              清空搜索
            </button>
          </p>
        ) : null}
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
        {/* Not everything worth knowing is a key: these are the buttons people ask about. */}
        <h3>界面上这几个按钮</h3>
        <p className="hint">都是点一下的事，不需要记住任何语法。</p>
        <table className="book-table">
          <tbody>
            {tips.map((tip) => (
              <tr key={tip.label}>
                <td className="help-keys">{tip.label}</td>
                <td>{tip.where}</td>
              </tr>
            ))}
          </tbody>
        </table>
        {/* Driven by guards.ts: the list cannot drift from what the app actually asks. */}
        <h3>会先问你一句的动作</h3>
        <p className="hint">这些点下去有东西会没，所以都会先弹一句、等你确认。</p>
        <table className="book-table">
          <tbody>
            {guards.map((guard) => (
              <tr key={guard.id}>
                <td className="help-keys">{guard.label}</td>
                <td>{guard.cost}</td>
              </tr>
            ))}
          </tbody>
        </table>

        {/* The same sentences the notices use, so 「这个错是什么意思」 has an answer that cannot drift. */}
        <h3>出错时这些话是什么意思</h3>
        <p className="hint">照着「怎么办」那一列做就行；都是界面自己会说的话。</p>
        <table className="book-table">
          <tbody>
            {refusals.map((entry) => (
                <tr key={entry.id}>
                  <td className="help-keys">{entry.message}</td>
                  <td>{entry.hint}</td>
                </tr>
              ))}
          </tbody>
        </table>
        </div>
      </section>
    </div>
  );
}
