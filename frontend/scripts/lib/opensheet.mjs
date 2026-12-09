// Opening a sheet through CDP is three steps that must happen in this order, and a hash-only
// navigation silently skips the middle one. That mistake has now been made twice: once by hand, once
// in a fresh script that "knew" the rule from the notes. So it lives here instead of in notes.
//
// The rule, in one place:
//   1. navigate to the app with a *fresh* query string, so the document is really reloaded;
//   2. write the API base (and dismiss the first-run card) on that origin;
//   3. navigate again with a *different* fresh query string plus `#path=…` — reusing the query string
//      from step 1 leaves the URL identical up to the fragment, which is a same-document navigation
//      and never applies what step 2 wrote;
//   4. wait for real rows.
//
// Callers pass the CDP api they already have: `{ send, evaluate, delay }`.

let counter = 0;

/** A query string that differs from the last one this process used, even within the same millisecond. */
function bust(url) {
  counter += 1;
  const separator = url.includes("?") ? "&" : "?";
  return `${url}${separator}v=${Date.now()}-${counter}`;
}

/**
 * Open `sheet` in the page and resolve once it shows rows.
 *
 * Returns the row count seen. `api` is the service URL the page should talk to; `url` is where the
 * app is served; `ready` lets a caller wait for something more specific than any row.
 */
export async function openSheet(api, { url, sheet, cdp, attempts = 120, waitMs = 200 }) {
  const { send, evaluate, delay } = cdp;
  if (!url) throw new Error("openSheet needs the app url");
  if (!sheet) throw new Error("openSheet needs a sheet name");

  await send("Page.enable");
  await send("Page.navigate", { url: bust(url) });
  await delay(1200);
  await evaluate(
    `localStorage.setItem('csvx.apiBase', ${JSON.stringify(api)});
     localStorage.setItem('csvx.firstrun.dismissed', '1'); 'ok'`,
  );
  await send("Page.navigate", { url: `${bust(url)}#path=${encodeURIComponent(sheet)}` });

  for (let attempt = 0; attempt < attempts; attempt += 1) {
    const rows = await evaluate(`document.querySelectorAll('.grid tbody tr').length`);
    if (rows > 0) return rows;
    await delay(waitMs);
  }
  const text = await evaluate(`document.body.innerText.replace(/\\s+/g, ' ').slice(0, 160)`);
  throw new Error(`openSheet: no rows after ${attempts} tries — the page reads: ${text}`);
}
