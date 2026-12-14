#!/usr/bin/env bash
# bot.sh CMD [ARGS]: crsim-bot loop, in its own target dir (target/bot) so it never waits on the porters' lock.
#   build            cargo build --profile conform -p crsim-bot: diagnostics only, real exit code
#   clippy           cargo clippy -p crsim-bot -D warnings
#   arena [ARGS]     build, then crsim-arena --tables T ARGS (e.g. --a heuristic --b random --games 200)
# CRSIM_JOBS caps cargo -j and arena threads (default 4). CRSIM_TABLES overrides the tables dir.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
jobs=${CRSIM_JOBS:-4}
tables=${CRSIM_TABLES:-$HOME/.crsim/tables/16.635.8}
export CARGO_TARGET_DIR=$here/target/bot
manifest=(--manifest-path "$here/Cargo.toml")

quiet() {
  local log rc=0
  log=$(mktemp)
  "$@" > "$log" 2>&1 || rc=$?
  grep -E '^(error|warning)|: (error|warning)(\[|:)' "$log" | head -n 60 || true
  if [[ $rc -eq 0 ]]; then grep -E '^ *Finished' "$log" | tail -n 1 || true; else tail -n 3 "$log"; fi
  rm -f "$log"
  return "$rc"
}

build() { quiet cargo build "${manifest[@]}" --profile conform -p crsim-bot -j "$jobs" --message-format short; }

cmd=${1:-}
shift || true
case $cmd in
  build) build ;;
  clippy) quiet cargo clippy "${manifest[@]}" -p crsim-bot --all-targets -j "$jobs" --message-format short -- -D warnings ;;
  arena) build && "$CARGO_TARGET_DIR/conform/crsim-arena" --tables "$tables" --threads "$jobs" "$@" ;;
  *) sed -n '2,7p' "$0"; exit 2 ;;
esac
