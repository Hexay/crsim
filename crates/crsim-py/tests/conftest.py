"""Tests that play battles take the tables ``crsim.tables_dir()`` finds (``CRSIM_TABLES`` or
``~/.crsim/tables/<default version>``) and skip without them."""

from __future__ import annotations

from pathlib import Path

import pytest

import crsim

BLUE = ["Knight", "Archer", "Fireball", "Arrows", "Giant", "Musketeer", "MiniPekka", "Valkyrie"]
RED = ["Golem", "Skeletons", "BabyDragon", "Cannon", "Fireball", "Log", "Musketeer", "IceGolemite"]


@pytest.fixture(scope="session")
def tables() -> Path:
    try:
        return crsim.tables_dir()
    except FileNotFoundError as e:
        pytest.skip(str(e))


@pytest.fixture
def vector(tables):
    v = crsim.VectorBattle(4, 2, tables=tables)
    v.reset([1, 2, 3, 4], BLUE, RED)
    return v
