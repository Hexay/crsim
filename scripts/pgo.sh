#!/usr/bin/env bash
# pgo.sh [wheel]: crsim's throughput bins (crsim-conform, crsim-env, crsim-bot, crsim-search) as `fast` + PGO in
# target/pgo, the profile retrained from scratch every run (instrumented build in target/pgo-gen, raw profiles in
# target/pgo-data). Training: crsim-bench steps and fork, crsim-smoke on the first 10 cases of the corpus's refs (all
# streams) and gen (idle) groups, crsim-envbench (one env, vec env 64 x 1 and x 4 threads, reset, fork, lookahead) and
# crsim-arena (planner vs heuristic). CRSIM_DATA holds crsim-corpus/16.635.8 (default ../data); CRSIM_TABLES
# overrides the tables dir.
# `wheel` also builds the crsim-py wheel into target/pgo-wheels (maturin, profile `pgo`), trained by its own run of
# scripts/pgo_wheel.py (CRSIM_PYTHON: a python3 with numpy; default uv run --with numpy).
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
wheel=0
for a in "$@"; do
  case $a in wheel) wheel=1 ;; *) echo "usage: pgo.sh [wheel]" >&2; exit 2 ;; esac
done
packages=(-p crsim-conform -p crsim-env -p crsim-bot -p crsim-search)

# Runs a build under CRSIM_LOCK, prints diagnostics and cargo's last line, keeps its exit code.
locked_quiet() {
  local log rc=0
  log=$(mktemp)
  ${CRSIM_LOCK:+flock -o "$CRSIM_LOCK"} "$@" > "$log" 2>&1 || rc=$?
  grep -E '^(error|warning)|: error' "$log" | head -n 20 || true
  tail -n 1 "$log"; rm -f "$log"
  return "$rc"
}

# RUSTFLAGS replaces ~/.cargo/config.toml's rustflags, so these builds use the default linker.
build() {
  RUSTFLAGS=$2 locked_quiet cargo build --manifest-path "$here/Cargo.toml" --profile "$1" "${packages[@]}" --bins \
    -j "$jobs" --message-format short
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
gen=$here/target/pgo-gen
"$gen/crsim-bench" steps --tables "$tables" --corpus "$corpus" | tail -n 1
"$gen/crsim-bench" fork --tables "$tables" --corpus "$corpus" --clones 200 > /dev/null
smoke refs --streams rng,events,state
smoke gen --streams rng,events --idle true
"$gen/crsim-envbench" --tables "$tables" --decisions 20000 --count 64 --threads 1,4 | grep -E '^(single|fork)'
"$gen/crsim-arena" --tables "$tables" --a planner --b heuristic --games 1 --threads 1 --seed 1 | tail -n 1
"$profdata" merge -o "$data/merged.profdata" "$data"/*.profraw
use="-Cprofile-use=$data/merged.profdata"
build pgo "$use"
echo "pgo: target/pgo built from $(find "$data" -name '*.profraw' | wc -l) raw profiles"

wheel() {
  rm -rf "$here/target/$2"
  RUSTFLAGS=$3 locked_quiet maturin build --manifest-path "$here/crates/crsim-py/Cargo.toml" --profile "$1" \
    --out "$here/target/$2" -j "$jobs"
}

# The wheel's crates get other symbol hashes than the bins', so it trains on its own run (scripts/pgo_wheel.py).
[[ $wheel -eq 1 ]] || exit 0
command -v maturin > /dev/null || { echo "no maturin on PATH (uv tool install maturin)" >&2; exit 2; }
read -r -a py <<< "${CRSIM_PYTHON:-uv run -q --no-project --with numpy python3}"
wdata=$data/wheel; mkdir -p "$wdata"
wheel pgo-gen pgo-gen-wheels "-Cprofile-generate=$wdata"
rm -rf "$wdata/pkg"; python3 -m zipfile -e "$(ls "$here"/target/pgo-gen-wheels/*.whl)" "$wdata/pkg"
"${py[@]}" "$here/scripts/pgo_wheel.py" "$wdata/pkg" "$tables"
"$profdata" merge -o "$wdata/merged.profdata" "$wdata"/*.profraw
wheel pgo pgo-wheels "-Cprofile-use=$wdata/merged.profdata"
ls "$here"/target/pgo-wheels/*.whl
