//! The assignment of a row and the follow of a card play.

use std::sync::Arc;

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::tower_entity;
use crate::battle::unit::unit_data::UnitData;

use super::*;

pub fn assign(w: &mut BattleWorld, ctl: &mut ChampionController, row: Option<Arc<UnitData>>) {
    if let Some(r) = &row {
        ctl.cooldown_full_ms = r.ability.as_ref().expect("a champion row with an ability").cooldown_ms;
    }
    ctl.champion = row;
    ctl.cooldown_ms = 0;
    ctl.deploy_index = -1;
    step::compute(w, ctl);
}

pub fn card_played(
    w: &mut BattleWorld,
    ctl: &mut ChampionController,
    side: i32,
    played: Option<Arc<UnitData>>,
    index: i32,
) -> bool {
    let Some(played) = played else {
        return false;
    };
    if side != super::side(w, ctl) {
        return false;
    }
    if (allow_dynamic_reassignments(w, ctl) || ctl.champion.is_none())
        && slot_of(w, ctl, &played) == 0
    {
        let mut take = ctl.champion.is_none();
        if !take {
            take = slot_deploy_index(w, ctl, 1) > ctl.deploy_index
                || slot_deploy_index(w, ctl, 2) > ctl.deploy_index;
        }
        if take {
            ctl.cooldown_ms = 0;
            ctl.cooldown_full_ms =
                played.ability.as_ref().expect("a champion row with an ability").cooldown_ms;
            ctl.champion = Some(played.clone());
            ctl.deploy_index = -1;
            step::compute(w, ctl);
        }
    }
    match &ctl.champion {
        Some(champion) if played.name == champion.name && index > ctl.deploy_index => {}
        _ => return false,
    }
    ctl.follow(index);
    true
}

/// The champion in the king's slot `n`, answered from `ctl` for its own slot (it is out of the
/// king's holder while its caller holds it).
pub fn slot_champion(w: &BattleWorld, ctl: &ChampionController, n: i32) -> Option<Arc<UnitData>> {
    if n == ctl.slot {
        return ctl.champion.clone();
    }
    tower_entity::champion_slot(w, ctl.king, n).and_then(|s| s.champion.clone())
}

/// `king.championSlot(n).deployIndex`, answered from `ctl` for its own slot.
fn slot_deploy_index(w: &BattleWorld, ctl: &ChampionController, n: i32) -> i32 {
    if n == ctl.slot {
        return ctl.deploy_index;
    }
    tower_entity::champion_slot(w, ctl.king, n)
        .expect("the king's champion slots")
        .deploy_index
}

/// `king.championSlotOf(played)` (TowerEntity:436) with this slot answered from `ctl`.
fn slot_of(w: &BattleWorld, ctl: &ChampionController, champion: &UnitData) -> i32 {
    for slot in 1..=2 {
        if let Some(followed) = slot_champion(w, ctl, slot)
            && followed.name == champion.name
        {
            return slot;
        }
    }
    0
}
