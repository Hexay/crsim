"""pgo_wheel.py PKGDIR TABLES: PGO training for the crsim-py wheel (see scripts/pgo.sh).

Loads the instrumented _crsim extension unpacked in PKGDIR directly (not the installed crsim package), then
drives what Python users run: a 64-env vector stepping whole games with autoreset (random legal plays, x1 and x4
threads), the heuristic bot on seat 0, explicit resets, and fork_from lookaheads into a second vector.
"""
import glob
import importlib.util
import os
import sys

import numpy as np

COUNT, FORKS, LOOKAHEAD = 64, 8, 5
DECKS = (
    ["Knight", "Archer", "Fireball", "Arrows", "Giant", "Musketeer", "MiniPekka", "Valkyrie"],
    ["Golem", "Skeletons", "BabyDragon", "Cannon", "Fireball", "Log", "Musketeer", "IceGolemite"],
)


def load(pkgdir):
    so = glob.glob(os.path.join(pkgdir, "crsim", "_crsim*.so"))[0]
    spec = importlib.util.spec_from_file_location("crsim._crsim", so)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def random_actions(env, rng, count):
    masks = env.masks().reshape(2 * count, -1).astype(bool)
    masks[:, 0] = False
    choice = (rng.random(masks.shape) * masks).argmax(1)
    play = (rng.integers(4, size=2 * count) == 0) & masks.any(1)
    return np.where(play, choice, 0)


def reset(env, count, seeds):
    env.reset(list(seeds), DECKS[0] * count, DECKS[1] * count)


def train(crsim, tables, threads, decisions, rng):
    env = crsim.VectorEnv(tables, COUNT, threads)
    reset(env, COUNT, range(COUNT))
    env.set_autoreset(True)
    look = crsim.VectorEnv(tables, FORKS, threads)
    reset(look, FORKS, range(FORKS))
    bots = crsim.Bots("heuristic", "revealed", 1)
    actions = env.actions()
    for step in range(decisions // COUNT):
        acts = random_actions(env, rng, COUNT)
        acts[0::2] = bots.act(env, list(range(COUNT)), [0] * COUNT)
        actions[:] = acts
        env.step()
        if step % 16 == 0:
            seeds = [step * FORKS + k for k in range(FORKS)]
            look.fork_from(env, step % COUNT, step % 2, list(range(FORKS)), shuffles=seeds, seeds=seeds)
            for _ in range(LOOKAHEAD):
                look.actions()[:] = random_actions(look, rng, FORKS)
                look.step()
        if step % 64 == 63:
            env.reset_env(step % COUNT, step)


def main():
    crsim = load(sys.argv[1])
    rng = np.random.default_rng(1)
    for threads in (1, 4):
        train(crsim, sys.argv[2], threads, 40000, rng)
    print("pgo wheel training done")


if __name__ == "__main__":
    main()
