// Opening a menu item is not a click: the menubar toggles, so a blind click on an already-open
// menu closes it and the item that follows is never there. `check_exportcolumns_e2e.mjs` did exactly
// that and only passed because the page happened to be freshly loaded.
//
// One implementation, used by every E2E script: press Escape first, click the menu, look for the item,
// and try again a couple of times before failing with the menu's own contents.

/** A row that exists but is inert is not a missing row: saying "no such item" would be a lie. */
export function menuItemOutcome(state) {
  if (!state || !state.found) return "retry";
  return state.disabled ? "disabled" : "clicked";
}

export function disabledItemMessage(menuLabel, itemLabel, reason) {
  const why = reason ? `：${reason}` : "（按钮被禁用）";
  return `「${itemLabel}」在「${menuLabel}」菜单里，但当前不可用${why}`;
}

export async function openMenuItem(api, menuLabel, itemLabel, attempts = 3) {
  for (let attempt = 0; attempt < attempts; attempt += 1) {
    await api.evaluate(`(() => {
      document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      return true;
    })()`);
    await api.sleep(120);
    await api.evaluate(`(() => {
      const button = [...document.querySelectorAll('.menubar-row .menu > button')]
        .find((node) => node.textContent.trim() === ${JSON.stringify(menuLabel)});
      if (!button) throw new Error(${JSON.stringify(`no menu button ${menuLabel}`)});
      button.click();
      return true;
    })()`);
    await api.sleep(200);
    const state = await api.evaluate(`(() => {
      const item = [...document.querySelectorAll('.menu-list .menu-item')]
        .find((node) => node.textContent.includes(${JSON.stringify(itemLabel)}));
      if (!item) return { found: false, disabled: false, reason: '' };
      const disabled = item.disabled === true || item.getAttribute('aria-disabled') === 'true';
      if (disabled) return { found: true, disabled: true, reason: (item.title || '').trim() };
      item.click();
      return { found: true, disabled: false, reason: '' };
    })()`);
    const outcome = menuItemOutcome(state);
    if (outcome === "clicked") return;
    // A disabled row is a stable fact, not a race: retrying it would only burn
    // three menu toggles and then report the item as absent.
    if (outcome === "disabled") throw new Error(disabledItemMessage(menuLabel, itemLabel, state.reason));
  }
  const seen = await api.evaluate(
    `[...document.querySelectorAll('.menu-list .menu-item')].map((node) => node.textContent.trim())`,
  );
  throw new Error(`${menuLabel}菜单里没有${itemLabel}（现有：${(seen ?? []).join(" / ")}）`);
}
