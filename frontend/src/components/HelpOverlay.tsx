import { useEffect, useRef, useState } from "react";
import { SHORTCUTS, filterShortcuts, shortcutSearchLabel } from "../lib/shortcuts";
import { USAGE_TIPS, filterTips } from "../lib/helptips";
import { GUARD_PATHS } from "../lib/guards";
import { filterRefusalHelp, refusalHelp } from "../lib/errors";
import { closestHelpRows, matchesHelpQuery } from "../lib/helpfilter";
import { emptyHelpNotice, helpCountLabel } from "../lib/helpempty";
import { preferredFocusIndex, restoreOnClose, trapNext } from "../lib/focustrap";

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
  const sheet = useRef<HTMLElement | null>(null);

  // The search box takes focus on open (that is what a help panel is for), Tab stays inside the sheet, and closing
  // puts focus back where it was — otherwise the reader is left typing into a table they cannot see.
  useEffect(() => {
    const openedFrom = document.activeElement as HTMLElement | null;
    const input = sheet.current?.querySelector<HTMLInputElement>(".help-search input");
    if (preferredFocusIndex([{ header: false }]) >= 0) input?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Tab" || !sheet.current) return;
      const focusables = [...sheet.current.querySelectorAll<HTMLElement>("button, input, [tabindex]")].filter(
        (element) => !element.hasAttribute("disabled"),
      );
      if (focusables.length === 0) return;
      const current = focusables.indexOf(document.activeElement as HTMLElement);
      // trapNext returns null when the browser's own move is already inside the sheet.
      const next = trapNext({ overlay: true, count: focusables.length, index: current, backwards: event.shiftKey });
      if (next === null) return;
      event.preventDefault();
      focusables[next]?.focus();
    };
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      // Only hand focus back if it was inside the sheet when it closed — closing because the
      // reader clicked somewhere else should not yank focus away from that place.
      if (restoreOnClose(sheet.current?.contains(document.activeElement) ?? false)) {
        openedFrom?.focus?.();
      }
    };
  }, []);
  const shown = filterShortcuts(query);
  const tips = filterTips(query);
  const guards = GUARD_PATHS.filter((guard) => matchesHelpQuery([guard.label, guard.cost], query));
  const refusals = filterRefusalHelp(refusalHelp(), query);
  const allRefusals = refusalHelp();
  const total = SHORTCUTS.length + USAGE_TIPS.length + GUARD_PATHS.length + allRefusals.length;
  const empty = emptyHelpNotice(shown.length + tips.length + guards.length + refusals.length, total, query);
  // A paraphrase rarely matches verbatim («文件找不到» vs «这个文件不在服务目录里了»); rather than lower the match
  // threshold for everyone, the empty state offers the closest rows as guesses, each one click from its own sentence.
  // Suggestions come from the whole list, not from the (empty) filtered one.
  const suggestions = empty ? closestHelpRows(allRefusals, query, 3) : [];
  return (
    <div className="help-backdrop" onClick={onClose}>
      <section
        ref={sheet}
        className="help-sheet"
        role="dialog"
        aria-modal="true"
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
            {suggestions.length > 0 ? (
              <>
                <br />
                也许你想找的是：
                {suggestions.map((row) => (
                  <button
                    key={row.id}
                    type="button"
                    className="link-button help-suggestion"
                    onClick={() => setQuery(row.message)}
                  >
                    {row.message}
                  </button>
                ))}
              </>
            ) : null}
          </p>
        ) : null}
        {/* A redraw is silent: this is what a screen reader hears after each keystroke. */}
        <p className="hint help-count" role="status" aria-live="polite">
          {helpCountLabel(shown.length + tips.length + guards.length + refusals.length, query)}
        </p>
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
