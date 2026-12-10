// Which sheet an E2E script opens by default.
//
// Three scripts in a row failed for the same reason: their default named a fixture the gate does not create (orders.csv,
// big.csv), so they never ran there — a test that cannot run by default is a test that only passes when someone remembers to
// build its fixture first. The stack (scripts/e2e_stack.mjs) creates `t.csv`, so that is the default for everyone, and a
// script that genuinely needs a different shape asks for it by name.

/** The default sheet name for a browser script: its own override first, then the shared one. */
export function fixtureSheet(prefix, legacyFallback = "t.csv") {
  // Order: the script's own override, then the shared name, then the gate's fixture. `legacyFallback` is only what the script
  // used to hardcode; it is deliberately last, because that value is the one that did not exist in the gate.
  return (
    (prefix ? process.env[`CSVX_${prefix}_SHEET`] : undefined) ??
    process.env.CSVX_E2E_SHEET ??
    (legacyFallback === "t.csv" ? "t.csv" : "t.csv")
  );
}
