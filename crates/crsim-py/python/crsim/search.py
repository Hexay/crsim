"""Batched Gumbel root search (crsim-search) over a vector's battles, guided by a Python evaluator.

The search plans in joint actions: ``WAITS`` waits of ``WAIT_DECISIONS`` decisions, then every play
(``slot * cols * rows + tile``), then the abilities. :func:`env_action` turns one into the env action to step.
"""

from __future__ import annotations

from collections.abc import Callable, Sequence

import numpy as np

from . import _crsim
from .vector import VectorBattle

WAIT_DECISIONS = (1, 2, 4, 8)
WAITS = len(WAIT_DECISIONS)

Evaluate = Callable[[np.ndarray, np.ndarray], tuple[np.ndarray, np.ndarray]]
"""``evaluate(obs (n, seat_ints) int32, masks (n, actions) uint8) -> (logits (n, joint) f32, values (n,) f32)``"""


def joint_size(vector: VectorBattle) -> int:
    return WAITS + vector.schema.actions - 1


def env_action(joint: int) -> int:
    """The env action a joint action steps first (a wait of any length steps 0)."""
    return 0 if joint < WAITS else joint - WAITS + 1


def gumbel_search(
    vector: VectorBattle,
    envs: Sequence[int],
    seats: Sequence[int],
    evaluate: Evaluate | None,
    pool: Sequence[str],
    *,
    sampled: int = 16,
    simulations: int = 64,
    horizon: int = 200,
    seed: int = 0,
    c_visit: float = 50.0,
    c_scale: float = 1.0,
    rollout: str = "wait",
    threads: int | None = None,
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Searches running battles ``envs`` as ``seats``; returns ``(joint actions (R,), improved policies
    (R, joint), root values (R,))``. ``evaluate`` None searches with uniform priors and rollout values
    (``rollout`` ``wait`` or ``scripted``). ``pool`` is the cards the enemy's unseen deck places are dealt
    from (every deck card the opponent might hold); ``horizon`` is in ticks."""
    joints, policies, values = _crsim.gumbel_search(
        vector._env, [int(i) for i in envs], [int(s) for s in seats], evaluate, [str(c) for c in pool],
        int(sampled), int(simulations), int(horizon), int(seed), float(c_visit), float(c_scale), rollout, threads,
    )
    return joints, policies.reshape(len(joints), -1), values
