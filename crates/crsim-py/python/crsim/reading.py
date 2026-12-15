"""A vector's per-battle infos, faults, replays and metadata. Mixed into :class:`~crsim.VectorBattle`."""

from __future__ import annotations

import json
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np


@dataclass(frozen=True)
class Fault:
    """Why a battle's episode ended with no result: ``kind`` is ``refusal`` (a mechanic the simulator does not
    model, refused rather than approximated), ``bug`` or ``env_bug``."""

    kind: str
    error_class: str
    message: str
    signature: str
    """kind, error class and message with its numbers as ``#``: equal for faults of one cause"""
    tick: int


def load_json(source: str | Path | Mapping[str, Any]) -> dict[str, Any]:
    """A metadata export given as a mapping, JSON text or a JSON file's path."""
    if isinstance(source, Mapping):
        return dict(source)
    if isinstance(source, Path) or not str(source).lstrip().startswith("{"):
        return json.loads(Path(source).read_text(encoding="utf-8"))
    return json.loads(str(source))


class Reading:
    """Readers of a vector (needs ``_env``, ``schema``, ``infos``, ``observations``, ``masks``, ``metadata``)."""

    def info(self, index: int) -> dict[str, int]:
        """Battle ``index``'s info record by field name (``tick``, ``winner``, ``crowns_0``, ``reset``, ...)."""
        return {name: int(self.infos[index, i]) for name, i in self.schema.info.items()}

    def seat_info(self, index: int, seat: int) -> dict[str, Any]:
        """What ``seat`` of battle ``index`` is told after a step: the battle's tick, step, ``reset`` and
        ``truncated``, the ``winner`` (side, the draw code, or -1 while running), its ``crowns`` and
        ``crowns_enemy``, whether its last action was ``illegal`` (and ``illegal_total``), its last refusal,
        the episode's ``fault`` kind (``none``) and message, and its ``action_mask``."""
        s = self.schema
        info = self.infos[index]
        obs = self.observations[index, seat]
        refusal = int(obs[s.header["last_refusal"][0]])
        fault_code = int(info[s.info["fault"]])
        fault = self.fault(index) if fault_code else None
        return {
            "tick": int(info[s.info["tick"]]),
            "episode_step": int(info[s.info["episode_step"]]),
            "reset": bool(info[s.info["reset"]]),
            "truncated": bool(info[s.info["truncated"]]),
            "winner": int(info[s.info["winner"]]),
            "crowns": int(info[s.info[f"crowns_{seat}"]]),
            "crowns_enemy": int(info[s.info[f"crowns_{1 - seat}"]]),
            "illegal": int(info[s.info[f"illegal_{seat}"]]),
            "illegal_total": int(obs[s.header["illegal"][0]]),
            "first_side": int(info[s.info["first_side"]]),
            "not_modelled": int(info[s.info["not_modelled"]]),
            "last_refusal": s.refusals.get(refusal, str(refusal)),
            "last_run_refusal": int(obs[s.header["last_run_refusal"][0]]),
            "last_ability_run_refusal": int(obs[s.header["last_ability_run_refusal"][0]]),
            "fault": s.fault_names[fault_code],
            "fault_message": fault.message if fault else "",
            "fault_signature": fault.signature if fault else "",
            "action_mask": self.masks[index, seat].astype(np.int8),
        }

    # -- faults ----------------------------------------------------------------------------------------------

    def fault(self, index: int) -> Fault | None:
        """The fault that ended battle ``index``'s last episode, if one did."""
        fault = self._env.fault(int(index))
        return None if fault is None else Fault(*fault)

    def fault_counts(self) -> dict[str, int]:
        """Faults met since the vector was made, by signature."""
        return dict(self._env.fault_counts())

    def fault_kind_counts(self) -> dict[str, int]:
        kinds: dict[str, int] = {}
        for signature, n in self._env.fault_counts().items():
            kind = signature.split(" ", 1)[0]
            kinds[kind] = kinds.get(kind, 0) + n
        return kinds

    # -- replays ---------------------------------------------------------------------------------------------

    def replay_json(self, index: int) -> str:
        """Battle ``index``'s episode so far as a replay document (JSON text); needs ``LadderConfig.arena``."""
        return self._env.replay_json(int(index))

    def start_from_replays(
        self, indices: Sequence[int], replays: Sequence[str | Mapping[str, Any]], ticks: Sequence[int]
    ) -> None:
        """Starts battles mid-match: each is built from a replay document and driven by its commands to a
        decision tick (a multiple of ``decision_ticks``), then played on as any episode. All or nothing:
        a start that can't be made raises ``ValueError`` and changes no battle."""
        texts = [r if isinstance(r, str) else json.dumps(r) for r in replays]
        self._env.start_from_replays([int(i) for i in indices], texts, [int(t) for t in ticks])

    # -- metadata --------------------------------------------------------------------------------------------

    def write_metadata(self, path: str | Path) -> None:
        """Writes the metadata export, to keep beside a checkpoint."""
        Path(path).write_text(self._env.metadata_json() + "\n", encoding="utf-8")

    def check_metadata(self, saved: str | Path | Mapping[str, Any]) -> None:
        """Refuses a saved export (a checkpoint's) this vector would read differently: another schema, or a
        vocabulary that numbers any name differently (remap such a model's ids by name).

        :raises ValueError: naming the first difference
        """
        saved = load_json(saved)
        theirs = saved.get("schema", {})
        if theirs.get("version") != self.schema.version:
            raise ValueError(
                f"the saved export is of schema version {theirs.get('version')}, this vector's is {self.schema.version}"
            )
        for key, value in self.schema.metadata.items():
            if theirs.get(key) != value:
                raise ValueError(f"the saved export's schema differs in {key}")
        vocabulary = saved.get("vocabulary")
        if vocabulary is None:
            raise ValueError("the saved export has no vocabulary to check")
        self._env.check_vocabulary(json.dumps(vocabulary))
