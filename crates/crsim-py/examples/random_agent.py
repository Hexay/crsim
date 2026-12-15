"""Random legal actions for seat 0 against a random or scripted seat 1, both with one deck, for N games;
prints seat 0's win rate (about 0.5 against random).

    python examples/random_agent.py --games 32 --envs 16 --threads 4 [--opponent heuristic] [--tables DIR]
"""

from __future__ import annotations

import argparse
import time

import numpy as np

import crsim

DECK = ["Knight", "Archer", "Fireball", "Arrows", "Giant", "Musketeer", "MiniPekka", "Valkyrie"]


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--games", type=int, default=32)
    p.add_argument("--envs", type=int, default=16)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--opponent", default="random", help="random, or a bot: heuristic, planner, ...")
    p.add_argument("--play-rate", type=float, default=0.3, help="chance a random seat plays rather than waits")
    p.add_argument("--tables", default=None, help="tables folder or data version (default: CRSIM_TABLES)")
    p.add_argument("--seed", type=int, default=0)
    args = p.parse_args()

    v = crsim.VectorBattle(args.envs, args.threads, tables=args.tables)
    rng = np.random.default_rng(args.seed)
    bot = None if args.opponent == "random" else crsim.Bot(args.opponent, seed=args.seed)
    envs, red = list(range(args.envs)), [1] * args.envs
    v.reset([args.seed + i for i in envs], DECK, DECK)
    fault = v.schema.info["fault"]

    results = {"won": 0, "lost": 0, "drawn": 0, "faulted": 0}
    steps, start = 0, time.perf_counter()
    while results["won"] + results["lost"] + results["drawn"] < args.games:
        actions = crsim.random_actions(v.masks, rng, args.play_rate)
        if bot is not None:
            actions[:, 1] = bot.act(v, envs, red)
        v.step(actions)
        steps += 1
        for i in np.flatnonzero(v.dones):
            reward = v.rewards[i, 0]
            outcome = "faulted" if v.infos[i, fault] else "won" if reward > 0 else "lost" if reward < 0 else "drawn"
            results[outcome] += 1
    elapsed = time.perf_counter() - start

    games = results["won"] + results["lost"] + results["drawn"]
    print(f"data {v.data_version}: {games} games vs {args.opponent}, {steps * args.envs / elapsed:,.0f} decisions/s")
    print("seat 0: " + ", ".join(f"{n} {k}" for k, n in results.items()) + f": win rate {results['won'] / games:.3f}")


if __name__ == "__main__":
    main()
