"""What needs no game tables: tables lookup and action sampling."""

from __future__ import annotations

import numpy as np
import pytest

import crsim
from crsim.tables import TABLES_ENV


def test_a_data_version_is_read_from_the_tables_home(tmp_path, monkeypatch):
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.delenv(TABLES_ENV, raising=False)
    folder = tmp_path / ".crsim" / "tables" / "1.2.3"
    folder.mkdir(parents=True)
    assert crsim.tables_dir("1.2.3") == folder.resolve()


def test_the_environment_variable_names_the_default_folder(tmp_path, monkeypatch):
    monkeypatch.setenv(TABLES_ENV, str(tmp_path))
    assert crsim.tables_dir() == tmp_path.resolve()
    assert crsim.tables_dir(tmp_path) == tmp_path.resolve()


def test_missing_tables_name_the_fetch_command(tmp_path, monkeypatch):
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.delenv(TABLES_ENV, raising=False)
    with pytest.raises(FileNotFoundError, match=f"crsim-fetch tables {crsim.DEFAULT_DATA_VERSION}"):
        crsim.tables_dir()
    with pytest.raises(FileNotFoundError, match="crsim-fetch tables"):
        crsim.VectorBattle(1, tables=tmp_path / "nowhere")


def test_random_actions_take_open_actions_only():
    rng = np.random.default_rng(0)
    masks = (rng.random((64, 2, 50)) < 0.1).astype(np.uint8)
    masks[..., 0] = 1
    masks[0, 0, 1:] = 0
    actions = crsim.random_actions(masks, rng, play_rate=1.0)
    assert actions.shape == (64, 2) and actions.dtype == np.int32
    assert actions[0, 0] == 0
    picked = np.take_along_axis(masks, actions[..., None], axis=-1)[..., 0]
    assert picked.all()
    assert (actions > 0).sum() > 100
    assert not crsim.random_actions(masks, rng, play_rate=0.0).any()


def test_the_schema_version_is_the_native_modules():
    from crsim import _crsim

    assert crsim.SCHEMA_VERSION == _crsim.SCHEMA_VERSION
