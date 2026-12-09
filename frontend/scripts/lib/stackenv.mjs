// The env combos each browser E2E needs, built in one place so `e2e_stack up`
// prints them instead of leaving them to be remembered.
//
// The export-cap run is the one that hurts to forget: it defaults to the 4-row
// t.csv unless CSVX_EC_SHEET names the 200,000-row fixture, and the failure it
// produces then looks like a product bug rather than a missing variable.
import { BIG_SHEET } from "./sheetfixture.mjs";

export function envCombos({ apiPort, webPort, cdpPort, root, sheet = "" }) {
  const api = `http://127.0.0.1:${apiPort}`;
  const lines = [
    `CSVX_FE_API=${api} CSVX_FE_ROOT=${root} npm run test:api`,
    `CSVX_NOTICE_API=${api} npm run test:notice`,
    `CSVX_OLD_API=${api} npm run test:oldsrv`,
    `CSVX_VISUAL_API=${api} npm run test:visual`,
  ];
  if (sheet === BIG_SHEET) {
    lines.push(
      `CSVX_EC_FRONTEND=http://127.0.0.1:${webPort}/ CSVX_EC_API=${api} ` +
        `CSVX_EC_CDP=http://127.0.0.1:${cdpPort} CSVX_EC_SHEET=${BIG_SHEET} ` +
        `node scripts/check_exportcap_e2e.mjs`,
    );
  }
  return lines;
}
