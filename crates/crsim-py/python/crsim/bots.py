"""Scripted opponents (crsim-bot's heuristic and planner) playing seats of a vector's battles."""

from __future__ import annotations

from collections.abc import Sequence

import numpy as np

from . import _crsim
from .vector import VectorBattle


class Bot:
    """A scripted player for any number of ``(battle, seat)`` pairs; each pair keeps its own policy state,
    rebuilt when its battle starts a new episode.

    ``name``: ``heuristic``, ``h0`` (heuristic with every knob off), ``h:KNOBS``, ``planner`` or ``p:SPEC``
    (``key=value,...`` planner overrides, as ``crsim-arena`` takes them). ``info``: ``revealed`` (the bot sees
    only enemy cards played so far) or ``perfect``.
    """

    def __init__(self, name: str = "heuristic", info: str = "revealed", seed: int = 0):
        self._bots = _crsim.Bots(name, info, int(seed))

    def act(self, vector: VectorBattle, envs: Sequence[int], seats: Sequence[int]) -> np.ndarray:
        """Env actions for battles ``envs`` played as ``seats`` (a finished battle waits). A play aimed at a
        tile the mask closes moves to the nearest open tile of its slot (counted in ``snapped``)."""
        return self._bots.act(vector._env, [int(i) for i in envs], [int(s) for s in seats])

    @property
    def snapped(self) -> int:
        return int(self._bots.snapped)
