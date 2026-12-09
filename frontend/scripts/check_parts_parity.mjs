#!/usr/bin/env node
// The volume count is computed twice: `partCount()` in the browser decides how many links to
// draw, and `/export?parts=` decides whether to answer 422. If the two disagree the front-end
// offers a volume the server refuses (or hides one it would serve), so this script asks the
// live server about the same fixture the front-end function sees.
//
// Usage: node scripts/check_parts_parity.mjs <base-url> <path> <rows> [limit]
import { partCount } from "../src/lib/exportedges.ts";

const [base, path, rowsArg, limitArg] = process.argv.slice(2);
if (!base || !path) {
  console.error("用法: check_parts_parity.mjs <base-url> <path> [rows] [limit=100000]");
  process.exit(2);
}
// Rows come from the server unless given: /meta is the same count the volume guard reads.
const rows =
  rowsArg === undefined || rowsArg === "auto"
    ? Number(
        (
          await (
            await fetch(`${base}/meta?path=${encodeURIComponent(path)}`)
          ).json()
        ).rows,
      )
    : Number(rowsArg);
const limit = Number(limitArg ?? 100_000);
const needed = partCount(rows, limit);

// `parts` only applies to the zipped volume export (`archive=zip`); a plain CSV ignores it.
const q = (parts) =>
  `${base}/export?path=${encodeURIComponent(path)}&archive=zip&parts=${parts}&limit=${limit}`;

async function status(url) {
  // GET, not HEAD: the server answers GET only, and a 422 arrives before any packing starts.
  const response = await fetch(url).catch(() => null);
  if (!response) return 0;
  await response.body?.cancel();
  return response.status;
}

const problems = [];
const at = await status(q(needed));
if (at !== 200) problems.push(`parts=${needed}（前端算出的卷数）→ ${at}，应为 200`);
if (needed > 1) {
  const under = await status(q(needed - 1));
  if (under !== 422) problems.push(`parts=${needed - 1} → ${under}，应为 422（后端应拒绝）`);
}

if (problems.length > 0) {
  console.error("卷数不一致：");
  for (const line of problems) console.error("  -", line);
  process.exit(1);
}
console.log(`parts_parity=ok rows=${rows} limit=${limit} needed=${needed}`);
