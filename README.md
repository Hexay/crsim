<div align="center">

# crsim

**C**lash **R**oyale **Sim**ulator

[Quick Start](#quick-start) • [Speed](#speed) • [Python](#python) • [Features](#features) • [Crates](#crates) • [Contributing](#contributing)

</div>

crsim is a deterministic battle simulator for [Clash Royale](https://clashroyale.com/), the game by Supercell,
written in Rust. It plays a battle in 50 ms ticks on the game's own data tables and aims to match the game exactly:
same units, same targets, same positions, same outcome, on every tick.

> [!IMPORTANT]
> crsim is under heavy development. It targets one client build at a time, currently `17.456` (data versions
> `17.456.261206`, `261209`, `261210` and `261213`), and also plays the older `16.635.8` data.

## Goals

- **Parity**: Match the game tick for tick, checked against battles recorded in the game.
- **Honesty**: A battle crsim can't play exactly is refused with its reason, never played approximately.
- **Determinism**: Integer time and fixed-point math only; the same input always gives the same battle.
- **Speed**: Fast enough to train agents on: headless, one battle per thread or a vector of battles on a thread pool.
- **Testability**: Every rule is checked against recorded battles before it is accepted.

## Status

- Recorded battles: every one of the 1,920 battles recorded on data `17.456.261210` replays tick-exact, with no
  tolerance.
- Server replays: of 1,204,891 ladder and event replays, 1,204,887 end within a few ticks of the recorded end. This is
  a weaker check than the recorded battles: it compares the end of the battle, not every tick.

## Speed

crsim against [crforge](https://github.com/voonhous/crforge), the Java simulator it started from, on the same `16.635.8`
battles (Ryzen 9700X, medians of 3 alternating rounds; crforge measured after JIT warm-up, which flatters it).

| Workload | crsim vs crforge | with PGO (`scripts/pgo.sh`) |
| --- | ---: | ---: |
| Battle ticks/s, 1 thread | 1.21× | 1.33× |
| Battle ticks/s, 8 threads | 1.12× | 1.23× |
| RL env steps/s, 64 envs × 8 threads | 1.46× | 1.72× |
| Env reset | 10.6× (12 µs) | 11.4× |
| Fork a battle mid-game | 10.5× | 10.7× |
| 5-tick lookahead | 4.3× | 4.7× |

## Features

Checked items are implemented, but not all of them match the game everywhere yet.

- Battle
  - [x] Troops, buildings, spells, projectiles, area effects and buffs, from the game's tables
  - [x] Targeting, pathfinding, collisions, river jumps and knockback
  - [x] Evolutions, heroes and champion abilities
  - [x] Elixir, hands, card cycle, mirror and towers
- Modes
  - [x] Ladder and ranked 1v1
  - [x] 2v2
  - [x] Triple elixir, Showdown and multi-deck modes
  - [x] Draft modes, pick modes and Touchdown
  - [x] Clan war battles and duels, challenges and friendly battles
- Replays
  - [x] Plays the game's own replay documents
  - [x] Outcome walks over replay sets
  - [x] Per-tick traces for comparing against the game
- Learning
  - [x] Reinforcement learning environment: observation, action mask and reward, vectorised with fork and lookahead
  - [x] Replay labelling for behavioural cloning
  - [x] Search over battles (Gumbel root search)
  - [x] Heuristic and search-based bots, and an arena to pit them against each other

## Quick Start

You need Linux (other platforms are untested) and [Rust](https://rustup.rs/) 1.85 or newer. crsim ships no game data:
`crsim-fetch` downloads a data version's files from the game's public asset CDN and builds its tables as JSON in
`~/.crsim/tables/<data version>/` (about 1,000 files and a minute or two; downloads are cached in `~/.crsim/cache`).

```sh
git clone https://github.com/Hexay/crsim.git
cd crsim
cargo build --profile conform

target/conform/crsim-fetch versions                # the data versions it knows
target/conform/crsim-fetch tables 17.456.261213    # -> ~/.crsim/tables/17.456.261213/

T=~/.crsim/tables/17.456.261213

# Play a replay and write its per-tick observations
target/conform/crsim-smoke --scenario battle.replay.json --tables $T --ticks 20000 --out obs.jsonl --shape replay

# Outcome of every replay in a folder
target/conform/crsim-outcome --tables $T --out outcomes.jsonl --jobs 8 replays/

# Two bots, 200 games
target/conform/crsim-arena --tables $T --a planner --b heuristic --games 200
```

The `conform` profile is release with overflow checks on. Use `--profile fast` for throughput runs.

## Python

The `crsim` Python package wraps the reinforcement learning environment, the root search and the bots. It steps a
vector of battles on a native thread pool and exposes observations, action masks, rewards and infos as numpy arrays
without copying. You need Python 3.10+ and the tables above:

```sh
pip install ./crates/crsim-py      # for development: pip install maturin && maturin develop --release -m crates/crsim-py/Cargo.toml
```

```python
import numpy as np
import crsim

deck = ["Knight", "Archer", "Fireball", "Arrows", "Giant", "Musketeer", "MiniPekka", "Valkyrie"]
v = crsim.VectorBattle(64, threads=8)            # tables: CRSIM_TABLES, or tables="17.456.261213" / a folder
v.reset(list(range(64)), deck, deck)
rng = np.random.default_rng(0)
for _ in range(1000):
    v.step(crsim.random_actions(v.masks, rng))   # actions (64, 2); v.rewards is +1/-1/0 when v.dones is set
```

Each battle has two seats, and each seat sees the arena from its own side. Action 0 waits; the others play a hand card
on a tile or use a champion's ability (`v.schema.play(slot, col, row)`), and `v.schema` names every observation field.
Save `v.metadata` with your checkpoints: `v.check_metadata(saved)` refuses one whose schema or card ids differ.
`crsim.Bot("heuristic")` plays a seat as a scripted opponent and `crsim.gumbel_search` runs a root search guided by your
network. `crates/crsim-py/examples/random_agent.py` plays N games and prints the win rate; `pytest crates/crsim-py/tests`
runs the tests (the ones that need tables skip without them).

## Crates

| Crate | What it does |
| --- | --- |
| `crsim-fetch` | Downloads a data version's files from the game's CDN and builds its tables |
| `crsim-tables` | Loads a data version's game tables |
| `crsim-core` | The battle core: units, actions, buffs, modes and the replay player |
| `crsim-conform` | Conformance tools: `crsim-smoke`, `crsim-diff`, `crsim-suite`, `crsim-bench` |
| `crsim-label` | Replay outcomes and labels for behavioural cloning: `crsim-outcome`, `crsim-label` |
| `crsim-env` | The reinforcement learning environment |
| `crsim-search` | Net-guided root search over battles |
| `crsim-bot` | Heuristic and planner bots, the opponent model and `crsim-arena` |
| `crsim-py` | The `crsim` Python package |

## Contributing

Bug reports with a replay that crsim plays differently from the game are the most useful thing you can send.

Every rule needs evidence from a recorded battle, and a battle crsim can't play exactly must be refused rather than
approximated. Never commit game files or decompiled code.

```sh
cargo clippy --all-targets -- -D warnings
cargo test              # tests that need game tables or recorded battles skip without them
```

Set `CRSIM_DATA` to a folder of recorded battles to run the tests that need them.

## Legal

crsim is an independent project, not affiliated with or endorsed by Supercell. Clash Royale and its assets belong to
Supercell. `crsim-fetch` downloads the game's files for your own use; don't redistribute them or the tables built from
them. crsim is licensed under the [Apache License 2.0](LICENSE); see [NOTICE](NOTICE) for attributions.
