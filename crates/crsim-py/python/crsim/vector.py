"""``count`` Ladder battles stepped together on a native thread pool, read through numpy views."""

from __future__ import annotations

import json
import os
from typing import Any

import numpy as np

from . import _crsim
from .config import LadderConfig, SideSetup
from .facts import Facts
from .reading import Reading
from .schema import Schema
from .tables import tables_dir


class VectorBattle(Facts, Reading):
    """``count`` battles of two seats each, on ``threads`` threads.

    ``tables`` is a game tables folder or a data version (see :mod:`crsim.tables`). The arrays are views of
    the native buffers, made once and valid for the vector's life:

    - ``observations``: int32 ``(count, 2, seat_ints)``, each seat in its own frame (layout: ``schema``)
    - ``masks``: uint8 ``(count, 2, actions)``, 1 for an action the seat may take (0, wait, is always open)
    - ``actions``: int32 ``(count, 2)``, written by ``step(actions)`` or in place before ``step()``
    - ``rewards``: float32 ``(count, 2)``: +1 win, -1 loss, 0 draw, on the step that ends an episode; else 0
    - ``dones``: uint8 ``(count,)``; ``infos``: int32 ``(count, info_ints)`` (``info``, ``seat_info``)

    With autoreset (on by default) a finished battle restarts on the next step from its own seed sequence,
    keeping its decks; that step ignores its actions and sets the info's ``reset``. ``metadata`` (schema,
    config, vocabulary with data version and hash) belongs beside every checkpoint: ``check_metadata``.
    """

    def __init__(
        self,
        count: int,
        threads: int = 1,
        *,
        tables: str | os.PathLike[str] | None = None,
        config: LadderConfig | None = None,
    ):
        config = config or LadderConfig()
        self._tables_folder = str(tables_dir(tables))
        self._env = _crsim.VectorEnv(
            self._tables_folder,
            int(count),
            int(threads),
            decision_ticks=config.decision_ticks,
            level=config.level,
            tower_level=config.tower_level,
            max_ticks=config.max_ticks,
            mask_version=config.mask_version,
            arena=config.arena,
        )
        self.count = int(count)
        self.threads = int(self._env.threads())
        self.metadata: dict[str, Any] = json.loads(self._env.metadata_json())
        self.schema = s = Schema(self.metadata)
        self.mask_version = int(self.metadata["mask_version"])
        self.id_version = int(self.metadata["id_version"])
        vocabulary = self.metadata["vocabulary"]
        self.vocabulary: list[str] = list(vocabulary["names"])
        """every table row name, indexed by the ids observations carry"""
        self.buff_names: list[str] = list(vocabulary["buff_names"])
        """buff names, indexed by an entity row's buff slots"""
        self.vocabulary_size = len(self.vocabulary)
        self.data_version: str = vocabulary["data_version"]
        self.content_sha: str = vocabulary["content_sha"]
        self.vocabulary_hash: str = vocabulary["hash"]
        self.max_elixir = int(vocabulary["max_elixir"])
        self._ids = {name: i for i, name in enumerate(self.vocabulary)}
        self.observations = self._env.observations().reshape(self.count, 2, s.seat_ints)
        self.masks = self._env.masks().reshape(self.count, 2, s.actions)
        self.actions = self._env.actions().reshape(self.count, 2)
        self.rewards = self._env.rewards().reshape(self.count, 2)
        self.dones = self._env.dones()
        self.infos = self._env.infos().reshape(self.count, s.info_ints)

    # -- episodes --------------------------------------------------------------------------------------------

    def reset(self, seeds, deck0, deck1, slots0=None, slots1=None, setup0=None, setup1=None) -> None:
        """Starts every battle: one 32-bit seed per battle; ``deck0``/``deck1`` one deck (eight card names)
        for all battles or one per battle; ``slots`` the deck's evolution/hero slot flags, likewise;
        ``setup`` a :class:`SideSetup` for all battles or one (or None) per battle."""
        if len(seeds) != self.count:
            raise ValueError(f"{self.count} seeds are needed, got {len(seeds)}")
        self._env.reset(
            [int(x) for x in seeds],
            self._per_battle(deck0, "deck", str),
            self._per_battle(deck1, "deck", str),
            None if slots0 is None else self._per_battle(slots0, "slot flags", int),
            None if slots1 is None else self._per_battle(slots1, "slot flags", int),
            self._setups(setup0),
            self._setups(setup1),
        )

    def _per_battle(self, rows, what: str, kind) -> list:
        """One deck-sized row for all battles, or one per battle, flattened."""
        rows = list(rows)
        if rows and (isinstance(rows[0], str) or np.ndim(rows[0]) == 0):
            rows = [rows] * self.count
        if len(rows) != self.count:
            raise ValueError(f"one {what} for all battles or one per battle: {self.count} needed, got {len(rows)}")
        flat: list = []
        for row in rows:
            if len(row) != self.schema.deck_size:
                raise ValueError(f"a {what} row has {self.schema.deck_size} values, got {len(row)}")
            flat.extend(kind(x) for x in row)
        return flat

    def _setups(self, setups):
        if setups is None:
            return None
        rows = [setups] * self.count if isinstance(setups, SideSetup) else list(setups)
        if len(rows) != self.count:
            raise ValueError(f"one side setup for all battles or one per battle: {self.count} needed, got {len(rows)}")
        config = self.metadata["config"]
        level, tower_level = int(config["level"]), int(config["tower_level"])
        out = []
        for setup in rows:
            if setup is not None and not isinstance(setup, SideSetup):
                raise ValueError(f"a side setup is a SideSetup or None, got {type(setup).__name__}")
            out.append(None if setup is None else setup.flat(level, tower_level, self.schema.deck_size))
        return out

    def reset_env(self, index: int, seed: int) -> None:
        """Restarts one battle with a seed, keeping its decks."""
        self._env.reset_env(int(index), int(seed))

    def set_autoreset(self, autoreset: bool) -> None:
        self._env.set_autoreset(bool(autoreset))

    def set_autoreset_seeds(self, low: int, high: int) -> None:
        """The range autoreset draws episode seeds from."""
        for bound in (low, high):
            if not -(2**31) <= int(bound) < 2**31:
                raise ValueError(f"a battle seed is a 32-bit signed integer, got {bound}")
        self._env.set_autoreset_seeds(int(low), int(high))
        self.metadata["autoreset_seeds"] = {"min": int(low), "max": int(high)}

    @property
    def autoreset_seeds(self) -> tuple[int, int]:
        return tuple(self._env.autoreset_seeds())

    def episode_seed(self, index: int) -> int:
        return int(self._env.episode_seed(int(index)))

    def step(self, actions: np.ndarray | None = None) -> None:
        """Advances every battle one decision (``decision_ticks``); ``actions`` ``(count, 2)``, else ``actions``
        as it stands. An action the mask closes is refused and counted (``seat_info``'s ``illegal``)."""
        if actions is not None:
            np.copyto(self.actions, np.asarray(actions, dtype=np.int32).reshape(self.count, 2))
        self._env.step()

    # -- search support --------------------------------------------------------------------------------------

    def fork_from(self, source: VectorBattle | None, index, seat, targets, shuffles=None, seeds=None,
                  unseen_cards=None, unseen_slots=None) -> None:
        """Copies ``source``'s battle ``index`` (this vector's if None) into battles ``targets``. ``seat`` -1
        copies it exactly. ``seat`` 0 or 1 copies it as that seat may know it: a random seed per target
        (``seeds``), and with ``shuffles`` (one per target) the enemy's unseen cards re-dealt, from
        ``unseen_cards``/``unseen_slots`` when given, so a search never reads hidden information."""
        if source is not None and not isinstance(source, VectorBattle):
            raise TypeError("a vector forks from a VectorBattle")
        self._env.fork_from(
            None if source is None else source._env,
            int(index),
            int(seat),
            [int(t) for t in targets],
            None if shuffles is None else [int(x) for x in shuffles],
            None if seeds is None else [int(x) for x in seeds],
            None if unseen_cards is None else [[str(c) for c in cs] for cs in unseen_cards],
            None if unseen_slots is None else [[int(f) for f in fs] for fs in unseen_slots],
        )

    def enemy_seen(self, index: int, seat: int) -> list[str]:
        """The enemy cards ``seat`` has seen played."""
        return list(self._env.enemy_seen(int(index), int(seat)))

    def enemy_unseen_slots(self, index: int, seat: int) -> list[int]:
        return list(self._env.enemy_unseen_slots(int(index), int(seat)))

    def enemy_dealt(self, index: int, seat: int) -> list[str]:
        """The enemy cards a fork keeps (seen or queued); a deal pool must leave them out."""
        return list(self._env.enemy_dealt(int(index), int(seat)))

    def set_lookahead_reseed(self, seed: int | None) -> None:
        self._env.set_lookahead_reseed(None if seed is None else int(seed))

    def lookahead(self, indices, seats, actions, horizon_ticks: int) -> tuple[np.ndarray, np.ndarray]:
        """Per ``(battle, seat, action)``: a copy of the battle plays the action, then waits until
        ``horizon_ticks`` have passed or the match ends. Returns the copies' seat ``observations
        (n, seat_ints)`` and ``infos (n, info_ints)``; the vector's battles don't move."""
        s = self.schema
        n = len(indices)
        if n == 0:
            return np.zeros((0, s.seat_ints), np.int32), np.zeros((0, s.info_ints), np.int32)
        ints = lambda a: [int(x) for x in np.asarray(a, dtype=np.int32)]  # noqa: E731
        flat = self._env.lookahead(ints(indices), ints(seats), ints(actions), int(horizon_ticks))
        flat = flat.reshape(n, s.seat_ints + s.info_ints)
        return flat[:, : s.seat_ints].copy(), flat[:, s.seat_ints :].copy()

    # -- life ------------------------------------------------------------------------------------------------

    def close(self) -> None:
        """Nothing to release (the native vector goes with the object); kept for ``with`` blocks."""

    def __enter__(self) -> VectorBattle:
        return self

    def __exit__(self, *exc) -> None:
        self.close()
