// The HTTP paths this app calls, named once.
//
// They come from `scripts/endpoints.json` (generated copy in
// `src/lib/endpoints.generated.ts`), the same file the test harnesses read, so a path that
// exists in one place cannot go missing from the other without `tests/paths.test.mjs`
// saying so.
import { ENDPOINTS, type EndpointName } from "./endpoints.generated.ts";

export type { EndpointName };

/** Path for `name`, e.g. `PATHS.rows === "/rows"`. */
export const PATHS = ENDPOINTS;

/** All known paths, for callers that validate what they were given. */
export const KNOWN_PATHS: string[] = Object.values(ENDPOINTS);
