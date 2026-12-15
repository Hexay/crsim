"""crsim: a vectorised Clash Royale battle environment for reinforcement learning, on the crsim simulator.

    v = crsim.VectorBattle(64, threads=4)   # tables: see crsim.tables
    v.reset(list(range(64)), deck_a, deck_b)
    v.step(crsim.random_actions(v.masks, np.random.default_rng(0)))

``examples/random_agent.py`` plays a whole run.
"""

from .actions import random_actions
from .bots import Bot
from .config import LadderConfig, SideSetup
from .facts import CARD_TABLES, SpellFacts, UnitFacts
from .reading import Fault
from .schema import SCHEMA_VERSION, Schema
from .search import gumbel_search
from .tables import DEFAULT_DATA_VERSION, tables_dir
from .vector import VectorBattle

__all__ = [
    "CARD_TABLES",
    "DEFAULT_DATA_VERSION",
    "SCHEMA_VERSION",
    "Bot",
    "Fault",
    "LadderConfig",
    "Schema",
    "SideSetup",
    "SpellFacts",
    "UnitFacts",
    "VectorBattle",
    "gumbel_search",
    "random_actions",
    "tables_dir",
]
