"""The layout of observations, masks, actions and infos, read from a vector's metadata.

Nothing here is hard-coded: sizes and field names come from ``metadata["schema"]`` and the few codes the
metadata does not list from the native module (``_crsim.codes()``). A metadata of another schema version is
refused, so a model is never fed a layout it was not trained on.

A seat's observation is ``header_ints`` header values, then ``max_entities`` entity rows of ``entity_ints``
(the first ``entity_count`` of them written). Actions: 0 waits; ``1 + slot * cols * rows + row * cols + col``
plays hand slot ``slot`` at a tile of the seat's own frame (row 0 is its back line); the last
``ability_slots`` actions tap a champion's ability.
"""

from __future__ import annotations

from collections.abc import Mapping
from typing import Any

import numpy as np

from . import _crsim

SCHEMA_VERSION = int(_crsim.SCHEMA_VERSION)

INT32_MIN = int(np.iinfo(np.int32).min)
INT32_MAX = int(np.iinfo(np.int32).max)

ID_HEADER_FIELDS = (
    "hand_card", "next_card", "deck", "enemy_seen", "pending_card",
    "ability_champion", "enemy_play_card", "enemy_play_cast", "queue",
)
"""Header fields that hold a vocabulary id (-1 for none); the entity field ``row`` does too."""


class Schema:
    """One schema version's layout. Besides the sizes (``seat_ints``, ``header_ints``, ``entity_ints``,
    ``max_entities``, ``actions``, ``info_ints``, ``cols``, ``rows``, ...) it maps names to positions:

    - ``header[name]``: a header field's indices in a seat observation (several for a list field)
    - ``entity[name]``: a field's index in an entity row
    - ``info[name]``: a field's index in a battle's info record
    - ``flags`` / ``play_flags``: flag bit values; ``play_kinds``: enemy play row kinds
    - ``refusals``: refusal names by code; ``fault_names``: fault kinds by the info's ``fault`` code
    - ``results``, ``kinds``, ``wait``, ``unknown`` (-1, a value the seat can't see), ``deck_size``, ...
    """

    def __init__(self, metadata: Mapping[str, Any], codes: Mapping[str, Any] | None = None):
        s = metadata["schema"]
        self.version = int(s["version"])
        if self.version != SCHEMA_VERSION:
            raise ValueError(f"metadata of schema version {self.version}; this package reads {SCHEMA_VERSION}")
        self.metadata = dict(s)
        for key in (
            "seat_ints", "header_ints", "entity_ints", "max_entities", "actions", "info_ints", "cols", "rows",
            "tile_units", "hand_slots", "ability_slots", "first_ability", "ability_ints", "pending_rows",
            "enemy_play_rows", "enemy_play_ints", "queue_slots", "buff_slots", "play_delay_ticks",
        ):
            setattr(self, key, int(s[key]))
        for key in (
            "state_names", "header_fields", "entity_fields", "info_fields", "flag_names", "play_kind_names",
            "play_flag_names", "fault_names",
        ):
            setattr(self, key, tuple(s[key]))
        self.scales = {name: int(v) for name, v in s["scales"].items()}
        self._check()
        self.header: dict[str, tuple[int, ...]] = {}
        for i, field in enumerate(self.header_fields):
            if field != "reserved":
                self.header[field] = (*self.header.get(field, ()), i)
        self.entity = {f: i for i, f in enumerate(self.entity_fields) if f != "reserved"}
        self.info = {f: i for i, f in enumerate(self.info_fields)}
        self.flags = {f: 1 << bit for bit, f in enumerate(self.flag_names)}
        self.play_kinds = {f: code for code, f in enumerate(self.play_kind_names)}
        self.play_flags = {f: 1 << bit for bit, f in enumerate(self.play_flag_names)}
        self.refusals = {code: n for code, n in enumerate(s["refusal_names"]) if n is not None}
        self.refusal_codes = {n: code for code, n in self.refusals.items()}
        c = dict(_crsim.codes() if codes is None else codes)
        self.results = dict(c.pop("results"))
        self.kinds = dict(c.pop("kinds"))
        for key, value in c.items():
            setattr(self, key, int(value))

    def _check(self) -> None:
        for name, fields, size in (
            ("header", self.header_fields, self.header_ints),
            ("entity", self.entity_fields, self.entity_ints),
            ("info", self.info_fields, self.info_ints),
        ):
            if len(fields) != size:
                raise ValueError(f"the metadata lists {len(fields)} {name} fields for {size} ints")
        if self.seat_ints != self.header_ints + self.max_entities * self.entity_ints:
            raise ValueError("the metadata's seat size is not its header plus its entity rows")
        if self.first_ability != 1 + self.hand_slots * self.cols * self.rows:
            raise ValueError("the metadata's first ability does not follow the wait and the plays")
        if self.actions != self.first_ability + self.ability_slots:
            raise ValueError("the metadata's action count is not the plays plus the abilities")

    # -- actions ---------------------------------------------------------------------------------------------

    def play(self, slot: int, col: int, row: int) -> int:
        """The action playing hand slot ``slot`` at tile ``(col, row)`` of the seat's frame."""
        if not (0 <= slot < self.hand_slots and 0 <= col < self.cols and 0 <= row < self.rows):
            raise ValueError(f"no play of slot {slot} at tile ({col}, {row})")
        return 1 + slot * self.cols * self.rows + row * self.cols + col

    def decode(self, action: int) -> tuple[int, int, int]:
        """A play action's ``(slot, col, row)``."""
        if not 0 < action < self.first_ability:
            raise ValueError(f"{action} is not a play action")
        slot, tile = divmod(action - 1, self.cols * self.rows)
        row, col = divmod(tile, self.cols)
        return slot, col, row

    def ability(self, slot: int) -> int:
        """The action tapping champion slot ``slot``'s ability."""
        if not 0 <= slot < self.ability_slots:
            raise ValueError(f"no ability slot {slot}")
        return self.first_ability + slot

    def is_ability(self, action: int) -> bool:
        return self.first_ability <= action < self.actions

    # -- reading ---------------------------------------------------------------------------------------------

    def field(self, observation: np.ndarray, name: str) -> np.ndarray | int:
        """A header field of an observation (or a batch, on the last axis): an int for a one-value field."""
        indices = self.header[name]
        if len(indices) == 1:
            value = observation[..., indices[0]]
            return int(value) if np.ndim(value) == 0 else value
        return observation[..., list(indices)]

    def entities(self, observation: np.ndarray) -> np.ndarray:
        """One seat observation's written entity rows, ``(entity_count, entity_ints)``."""
        rows = observation[self.header_ints :].reshape(self.max_entities, self.entity_ints)
        return rows[: int(observation[self.header["entity_count"][0]])]

    def columns(self, observation: np.ndarray) -> dict[str, np.ndarray]:
        """One seat observation's written entity rows as a column per field name."""
        rows = self.entities(observation)
        return {name: rows[:, i] for name, i in self.entity.items()}

    def observation_bounds(self, vocabulary_size: int, buff_count: int | None = None) -> tuple[np.ndarray, np.ndarray]:
        """Per-int ``(low, high)`` int32 bounds of a seat observation: ids in ``[-1, vocabulary_size)``, buff
        slots in ``[-1, buff_count)`` when given, codes and flags within their ranges, anything else int32."""
        low = np.full(self.seat_ints, INT32_MIN, dtype=np.int32)
        high = np.full(self.seat_ints, INT32_MAX, dtype=np.int32)

        def bound(indices, lo: int, hi: int) -> None:
            low[list(indices)], high[list(indices)] = lo, hi

        h = self.header
        for name in ID_HEADER_FIELDS:
            bound(h[name], -1, vocabulary_size - 1)
        bound(h["result"], 0, max(self.results.values()))
        for name in ("seat", "overtime", "hand_pending"):
            bound(h[name], 0, 1)
        bound(h["deck_slot"], 0, self.slot_evolution | self.slot_hero)
        forms = max(self.form_evolved, self.form_hero)
        bound(h["hand_form"], 0, forms)
        bound(h["enemy_play_form"], self.unknown, forms)
        bound(h["enemy_play_kind"], 0, len(self.play_kind_names) - 1)
        bound(h["enemy_play_flags"], 0, (1 << len(self.play_flag_names)) - 1)
        bound(h["enemy_seen_evolution"], self.unknown, INT32_MAX)
        bound(h["enemy_seen_evolution_need"], 0, INT32_MAX)
        rows = np.arange(self.max_entities) * self.entity_ints + self.header_ints
        bound(rows + self.entity["row"], -1, vocabulary_size - 1)
        if buff_count is not None:
            for b in range(self.buff_slots):
                bound(rows + self.entity[f"buff_{b}"], -1, buff_count - 1)
        bound(rows + self.entity["state"], self.no_state, len(self.state_names) - 1)
        bound(rows + self.entity["kind"], 0, max(self.kinds.values()))
        bound(rows + self.entity["side"], 0, 2)
        bound(rows + self.entity["flags"], 0, (1 << len(self.flag_names)) - 1)
        return low, high
