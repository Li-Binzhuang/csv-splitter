// Opening a menu item is not a click: the menubar toggles, so a blind click on an already-open
// menu closes it and the item that follows is never there. `check_exportcolumns_e2e.mjs` did exactly
// that and only passed because the page happened to be freshly loaded.
//
// One implementation, used by every E2E script: press Escape first, click the menu, look for the item,
// and try again a couple of times before failing with the menu's own contents.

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
    const clicked = await api.evaluate(`(() => {
      const item = [...document.querySelectorAll('.menu-list .menu-item')]
        .find((node) => node.textContent.includes(${JSON.stringify(itemLabel)}));
      if (!item) return false;
      item.click();
      return true;
    })()`);
    if (clicked) return;
  }
  const seen = await api.evaluate(
    `[...document.querySelectorAll('.menu-list .menu-item')].map((node) => node.textContent.trim())`,
  );
  throw new Error(`${menuLabel}菜单里没有${itemLabel}（现有：${(seen ?? []).join(" / ")}）`);
}
