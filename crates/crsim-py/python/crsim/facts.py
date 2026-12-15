"""What a player reads off a card, by vocabulary id: card types, spell and unit facts (crsim-env's ``facts``).
Mixed into :class:`~crsim.VectorBattle`."""

from __future__ import annotations

from dataclasses import dataclass

from . import _crsim

CARD_TABLES = {
    "spells_characters": "troop",
    "spells_buildings": "building",
    "spells_other": "spell",
}
"""The tables of the cards a deck can hold, and the card type of each."""


@dataclass(frozen=True)
class SpellFacts:
    """A spell cast on the enemy. Distances in game units; damage per target hit, over all waves and hits
    (0 for a spell whose damage comes from a buff or the characters it places)."""

    radius: int
    """the radius it hits around its target point, or a rolling spell's half width"""
    damage: int = 0
    tower_damage: int = 0
    """damage to a crown tower, 0 if it can't hit one"""
    hits_air: bool = True
    hits_ground: bool = True
    roll: int = 0
    """a rolling spell's length (it rolls towards the enemy); 0 for a circle"""
    max_targets: int = 0
    """0 for no limit"""


@dataclass(frozen=True)
class UnitFacts:
    """The first unit a troop or building card places. Distances in game units."""

    unit: int
    """the unit's vocabulary id, as an entity row's ``row`` names it"""
    range: int
    """its attack range, 0 if it does not attack"""
    buildings_only: bool = False
    """it targets buildings (and towers) only"""
    building: bool = False
    hitpoints: int = 0
    """one unit's hit points at the level asked"""


class Facts:
    """Card readers of a vector (needs ``_env``, ``_tables_folder``, ``_ids`` and ``metadata``)."""

    def card_id(self, name: str) -> int:
        """The vocabulary id of a table row name."""
        try:
            return self._ids[name]
        except KeyError:
            raise KeyError(f"the vocabulary has no row named {name}") from None

    def card_types(self) -> dict[int, str]:
        """``troop``, ``building`` or ``spell`` for every card a deck can hold, by vocabulary id."""
        return {
            self.card_id(name): card_type
            for table, card_type in CARD_TABLES.items()
            for name in _crsim.table_rows(self._tables_folder, table)
        }

    def _level(self, level: int | None) -> int:
        return int(self.metadata["config"]["level"]) if level is None else int(level)

    def spell_facts(self, level: int | None = None) -> dict[int, SpellFacts]:
        """:class:`SpellFacts` of every damaging enemy-targeted spell the simulator plays, by card id, at
        ``level`` (the vector's card level by default)."""
        return {
            card: SpellFacts(radius, damage, tower, air, ground, roll, targets)
            for card, radius, damage, tower, air, ground, roll, targets in self._env.spell_facts(self._level(level))
        }

    def unit_facts(self, level: int | None = None) -> dict[int, UnitFacts]:
        """:class:`UnitFacts` of every troop and building card the simulator plays, by card id, at ``level``."""
        return {
            card: UnitFacts(unit, reach, only_buildings, building, hitpoints)
            for card, unit, reach, only_buildings, building, hitpoints in self._env.unit_facts(self._level(level))
        }

    def is_deck_card(self, name: str) -> bool:
        """Whether a row name is a card a deck can hold."""
        return bool(self._env.is_deck_card(str(name)))
