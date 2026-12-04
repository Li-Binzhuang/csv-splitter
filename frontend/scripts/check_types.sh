#!/usr/bin/env bash
# Type-check the frontend exactly the way CI does, from one place.
#
# The command used to be copied by hand into notes and tickets, which is how a line ends up
# claiming a check nobody can re-run. `npm run typecheck` is the entry point; this script is
# what it runs.
set -euo pipefail
cd "$(dirname "$0")/.."
npx tsc --noEmit -p tsconfig.json
echo "typecheck=ok"
