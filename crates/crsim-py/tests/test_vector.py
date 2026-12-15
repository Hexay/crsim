"""The vector on real tables: arrays, legal play to the end of episodes, schema helpers, metadata, forks."""

from __future__ import annotations

import json

import numpy as np
import pytest
from conftest import BLUE, RED

import crsim


def play_until_done(v: crsim.VectorBattle, rng, limit: int = 3000) -> list[tuple[int, np.ndarray, dict]]:
    """Random legal play until every battle has ended once: (battle, rewards, info) at each end."""
    ends: dict[int, tuple] = {}
    for _ in range(limit):
        v.step(crsim.random_actions(v.masks, rng, 0.3))
        for i in np.flatnonzero(v.dones):
            ends.setdefault(int(i), (int(i), v.rewards[i].copy(), v.info(int(i))))
        if len(ends) == v.count:
            return list(ends.values())
    pytest.fail(f"only {len(ends)} of {v.count} battles ended in {limit} decisions")


def test_arrays_are_shaped_by_the_schema(vector):
    s, n = vector.schema, vector.count
    assert vector.observations.shape == (n, 2, s.seat_ints) and vector.observations.dtype == np.int32
    assert vector.masks.shape == (n, 2, s.actions) and vector.masks.dtype == np.uint8
    assert vector.actions.shape == (n, 2) and vector.rewards.shape == (n, 2) and vector.rewards.dtype == np.float32
    assert vector.dones.shape == (n,) and vector.infos.shape == (n, s.info_ints)
    assert vector.masks[..., s.wait].all()
    assert vector.data_version and len(vector.vocabulary) == vector.vocabulary_size
    hand = s.field(vector.observations[0, 0], "hand_card")
    assert all(vector.vocabulary[c] in BLUE for c in hand)


def test_random_legal_play_ends_every_episode_with_a_zero_sum_reward(vector):
    for i, rewards, info in play_until_done(vector, np.random.default_rng(0)):
        assert rewards.sum() == 0 and set(rewards) <= {-1.0, 0.0, 1.0}
        assert info["fault"] == 0, vector.fault(i)
        winner = info["winner"]
        if rewards[0] != 0:
            assert winner == (0 if rewards[0] > 0 else 1)
    for i in range(vector.count):
        assert vector.seat_info(i, 0)["illegal_total"] == 0


def test_steps_are_deterministic(tables):
    def run():
        v = crsim.VectorBattle(2, 2, tables=tables)
        v.reset([7, 8], BLUE, RED)
        rng = np.random.default_rng(3)
        for _ in range(150):
            v.step(crsim.random_actions(v.masks, rng, 0.3))
        return v.observations.copy()

    assert np.array_equal(run(), run())


def test_play_actions_round_trip_through_the_schema(vector):
    s = vector.schema
    for slot, col, row in [(0, 0, 0), (3, s.cols - 1, s.rows - 1), (1, 5, 7)]:
        assert s.decode(s.play(slot, col, row)) == (slot, col, row)
    assert s.ability(0) == s.first_ability and s.is_ability(s.actions - 1)
    with pytest.raises(ValueError):
        s.play(s.hand_slots, 0, 0)
    low, high = s.observation_bounds(vector.vocabulary_size, len(vector.buff_names))
    obs = vector.observations
    assert (obs >= low).all() and (obs <= high).all()


def test_seat_info_and_entities_read_the_arrays(vector):
    vector.step(np.zeros((vector.count, 2), np.int32))
    info = vector.seat_info(0, 1)
    assert info["tick"] == vector.metadata["config"]["decision_ticks"]
    assert info["fault"] == "none" and info["winner"] == -1
    assert info["action_mask"].shape == (vector.schema.actions,)
    columns = vector.schema.columns(vector.observations[0, 0])
    assert len(columns["row"]) > 0 and all(0 <= r < vector.vocabulary_size for r in columns["row"])


def test_metadata_round_trips_and_moved_ids_are_refused(vector, tmp_path):
    path = tmp_path / "metadata.json"
    vector.write_metadata(path)
    vector.check_metadata(path)
    vector.check_metadata(json.loads(path.read_text()))
    moved = json.loads(path.read_text())
    names = moved["vocabulary"]["names"]
    names[0], names[1] = names[1], names[0]
    with pytest.raises(ValueError):
        vector.check_metadata(moved)
    with pytest.raises(ValueError, match="schema"):
        vector.check_metadata({**moved, "schema": {**moved["schema"], "version": 0}})


def test_card_facts_cover_the_deck_cards(vector):
    types = vector.card_types()
    assert {types[vector.card_id(c)] for c in BLUE} == {"troop", "spell"}
    assert types[vector.card_id("Cannon")] == "building"
    spells = vector.spell_facts()
    fireball = spells[vector.card_id("Fireball")]
    assert fireball.radius > 0 and fireball.damage > fireball.tower_damage > 0
    units = vector.unit_facts()
    giant = units[vector.card_id("Giant")]
    assert giant.buildings_only and giant.hitpoints > units[vector.card_id("Knight")].hitpoints
    assert vector.unit_facts(level=1)[vector.card_id("Giant")].hitpoints < giant.hitpoints
    with pytest.raises(KeyError):
        vector.card_id("NoSuchCard")


def test_lookahead_and_forks_leave_the_battles_alone(vector):
    rng = np.random.default_rng(1)
    for _ in range(40):
        vector.step(crsim.random_actions(vector.masks, rng, 0.3))
    before = vector.observations.copy()
    obs, infos = vector.lookahead([0, 1], [0, 1], [0, 0], 20)
    assert obs.shape == (2, vector.schema.seat_ints) and infos.shape == (2, vector.schema.info_ints)
    assert np.array_equal(vector.observations, before)
    vector.fork_from(None, 0, -1, [2, 3])
    assert np.array_equal(vector.observations[2], before[0]) and np.array_equal(vector.observations[3], before[0])
    vector.fork_from(None, 0, 0, [1], shuffles=[5], seeds=[6])
    assert np.array_equal(vector.observations[1, 0], before[0, 0])


def test_decks_setups_and_bad_arguments(tables):
    v = crsim.VectorBattle(2, tables=tables, config=crsim.LadderConfig(level=9))
    v.reset([1, 2], [BLUE, RED], [RED, BLUE], setup0=crsim.SideSetup(towers="King_CannonTowers", king_level=11))
    hand = v.schema.field(v.observations[1, 0], "hand_card")
    assert all(v.vocabulary[c] in RED for c in hand)
    with pytest.raises(ValueError):
        v.reset([1, 2], BLUE[:7], RED)
    with pytest.raises(ValueError):
        v.reset([1], BLUE, RED)
    with pytest.raises(ValueError):
        v.reset([1, 2], ["NoSuchCard"] * 8, RED)
