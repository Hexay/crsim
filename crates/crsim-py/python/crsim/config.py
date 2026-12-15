"""How a vector plays its battles (:class:`LadderConfig`) and how one side starts (:class:`SideSetup`)."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass


@dataclass(frozen=True)
class LadderConfig:
    """Ladder battle settings; a field left None takes the simulator's default."""

    decision_ticks: int | None = None
    """game ticks (50 ms each) one ``step`` advances; 5 by default, 1 decides every tick"""
    level: int | None = None
    """the level every deck card plays at"""
    tower_level: int | None = None
    """the level of every tower"""
    max_ticks: int | None = None
    """the tick an episode is truncated at with no result; 0 (default) for none"""
    mask_version: int | None = None
    """2 (default): a play's mask opens only tiles the card lands on unmoved; 1: every tile of a playable slot"""
    arena: str | None = None
    """an arena row name, written into :meth:`VectorBattle.replay_json`; needed only to write replays"""


@dataclass(frozen=True)
class SideSetup:
    """One side's towers and levels at reset. A field left None takes the vector's :class:`LadderConfig`.
    A setup the tables can't hold refuses the whole reset with ``ValueError``."""

    towers: str | None = None
    """the tower troop: ``"King_PrincessTowers"`` (default), ``"King_CannonTowers"``, ``"King_KnifeTowers"``
    or ``"King_ChefTowers"``"""
    king_level: int | None = None
    """the king tower's level"""
    tower_level: int | None = None
    """the princess slots' tower level, within the tower troop's rarity"""
    card_levels: Sequence[int] | None = None
    """each deck card's level by deck index (eight), each within its card's rarity"""

    def flat(self, level: int, tower_level: int, deck_size: int) -> tuple[str, int, int, list[int]]:
        """The ``(towers, king_level, tower_level, card_levels)`` row the engine takes, defaults filled in."""
        return (
            "King_PrincessTowers" if self.towers is None else str(self.towers),
            tower_level if self.king_level is None else int(self.king_level),
            tower_level if self.tower_level is None else int(self.tower_level),
            [level] * deck_size if self.card_levels is None else [int(x) for x in self.card_levels],
        )
