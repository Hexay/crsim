#!/usr/bin/env bash
# pgo.sh: crsim-conform's bins as `fast` + PGO in target/pgo, the profile retrained from scratch every run
# (instrumented build in target/pgo-gen, raw profiles in target/pgo-data). Training: crsim-bench steps and
# fork, crsim-smoke on the first 10 cases of the corpus's refs (all streams) and gen (idle) groups.
# CRSIM_DATA holds crsim-corpus/16.635.8 (default ../data); CRSIM_TABLES overrides the tables dir.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
jobs=${CRSIM_JOBS:-4}
data=$here/target/pgo-data
corpus=${CRSIM_DATA:-$here/../data}/crsim-corpus/16.635.8
tables=${CRSIM_TABLES:-$HOME/.crsim/tables/16.635.8}
host=$(rustc -vV | sed -n 's/^host: //p')
profdata=$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-profdata
[[ -x $profdata ]] || { echo "no $profdata: rustup component add llvm-tools" >&2; exit 2; }
[[ -d $corpus ]] || { echo "no corpus at $corpus: set CRSIM_DATA" >&2; exit 2; }

# RUSTFLAGS replaces ~/.cargo/config.toml's rustflags, so these two builds use the default linker.
build() {
  local log rc=0
  log=$(mktemp)
  RUSTFLAGS=$2 ${CRSIM_LOCK:+flock -o "$CRSIM_LOCK"} cargo build --manifest-path "$here/Cargo.toml" --profile "$1" -p crsim-conform --bins \
    -j "$jobs" --message-format short > "$log" 2>&1 || rc=$?
  grep -E '^(error|warning)|: error' "$log" | head -n 20 || true
  tail -n 1 "$log"; rm -f "$log"
  return "$rc"
}

first() {
  python3 -c 'import json, sys; [print(c["id"], c["ticks"]) for c in json.load(open(sys.argv[1]))["cases"][:10]]' "$1"
}

smoke() {
  local group=$1 id ticks
  shift
  while read -r id ticks; do
    "$here/target/pgo-gen/crsim-smoke" --scenario "$corpus/$group/$id/scenario.json" --tables "$tables" \
      --ticks "$ticks" --out "$data/smoke.jsonl.zst" "$@" > /dev/null
  done < <(first "$corpus/$group/manifest-$group.json")
}

rm -rf "$data"; mkdir -p "$data"
build pgo-gen "-Cprofile-generate=$data"
"$here/target/pgo-gen/crsim-bench" steps --tables "$tables" --corpus "$corpus" | tail -n 1
"$here/target/pgo-gen/crsim-bench" fork --tables "$tables" --corpus "$corpus" --clones 200 > /dev/null
smoke refs --streams rng,events,state
smoke gen --streams rng,events --idle true
"$profdata" merge -o "$data/merged.profdata" "$data"/*.profraw
build pgo "-Cprofile-use=$data/merged.profdata"
echo "pgo: target/pgo built from $(find "$data" -name '*.profraw' | wc -l) raw profiles"
