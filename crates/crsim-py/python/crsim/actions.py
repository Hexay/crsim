"""Action sampling helpers for baselines and tests."""

from __future__ import annotations

import numpy as np


def random_actions(masks: np.ndarray, rng: np.random.Generator, play_rate: float = 1.0) -> np.ndarray:
    """A uniformly random legal non-wait action per seat with probability ``play_rate``, else the wait (0).
    ``masks`` is ``(..., actions)``; the result has its leading shape. A seat with nothing open waits."""
    open_plays = masks.astype(bool)
    open_plays[..., 0] = False
    keys = np.where(open_plays, rng.random(masks.shape), -1.0)
    chosen = keys.argmax(axis=-1).astype(np.int32)
    play = (rng.random(masks.shape[:-1]) < play_rate) & open_plays.any(axis=-1)
    return np.where(play, chosen, 0).astype(np.int32)
