// How to reach one menu item from whatever the menu bar is doing right now.
//
// A menu button is a toggle: clicking it while its dropdown is already open
// shuts it. An end-to-end check that always clicks therefore only works from
// the closed state, and it hides the open state behind an Escape it sends first
// — which also closes any dialog the caller wanted to keep. So the plan is
// derived from the state actually on screen.
export function menuOpenStep(openLabel, targetLabel) {
  const targetOpen = openLabel === targetLabel;
  return {
    // Escape only to get a *different* menu out of the way.
    pressEscape: openLabel !== null && !targetOpen,
    // Opening is only a click when the target is not already showing.
    clickMenu: !targetOpen,
  };
}
