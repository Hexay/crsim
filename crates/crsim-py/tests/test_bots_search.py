"""Scripted bots and the root search on a vector's battles."""

from __future__ import annotations

import numpy as np
import pytest
from conftest import BLUE, RED

import crsim
from crsim.search import WAITS, env_action, joint_size


def advanced(vector, steps: int = 30):
    rng = np.random.default_rng(2)
    for _ in range(steps):
        vector.step(crsim.random_actions(vector.masks, rng, 0.3))
    return vector


def test_a_bot_plays_legal_actions(vector):
    bot = crsim.Bot("heuristic", seed=1)
    envs, seats = list(range(vector.count)), [1] * vector.count
    played = 0
    for _ in range(200):
        actions = np.zeros((vector.count, 2), np.int32)
        actions[:, 1] = bot.act(vector, envs, seats)
        assert vector.masks[envs, seats, actions[:, 1]].all()
        played += int((actions[:, 1] > 0).sum())
        vector.step(actions)
    assert played > 0
    with pytest.raises(ValueError):
        crsim.Bot("nobody")


def test_search_returns_a_policy_per_root(vector):
    advanced(vector)
    pool = sorted(set(BLUE + RED))
    calls = []

    def evaluate(obs, masks):
        calls.append(len(obs))
        assert obs.shape[1] == vector.schema.seat_ints and masks.shape[1] == vector.schema.actions
        return np.zeros((len(obs), joint_size(vector)), np.float32), np.zeros(len(obs), np.float32)

    for net in (None, evaluate):
        joints, policies, values = crsim.gumbel_search(vector, [0, 1], [0, 1], net, pool, sampled=4, simulations=8,
                                                       horizon=40, seed=3)
        assert joints.shape == (2,) and values.shape == (2,)
        assert policies.shape == (2, joint_size(vector))
        assert np.allclose(policies.sum(axis=1), 1.0, atol=1e-4)
        for seat, j in enumerate(joints):
            assert vector.masks[seat, seat, env_action(int(j))]
    assert calls
    assert env_action(WAITS - 1) == 0 and env_action(WAITS) == 1
