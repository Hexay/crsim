//! The Clone's creator and a spawn's clone mark.

use super::inset;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::entity_holder;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity::{self, MOVEMENT_SLOT, TARGETING_SLOT};
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state::{ABILITY_FOLLOW_UP, DASHING};

pub fn make_clone(
    w: &mut BattleWorld,
    original: EntityRef,
    instigator: Option<EntityRef>,
    level_from: Option<EntityRef>,
    action: ActionRef,
) -> EntityRef {
    let row = w.ch(original).entity.data.clone();
    let clone_row = character_entity::clone_row(w, original);
    let from_x = w.we(original).view.x;
    let from_y = w.we(original).view.y;
    let original_name = w.we(original).name().to_owned();
    let counted = w.spawns.clone_counts.entry(original_name.clone()).or_insert(0);
    *counted += 1;
    let made = *counted - 1;
    let side = w.we(original).side();
    // Without a leveling instigator (a unit's own clone) the clone takes the original's level.
    let from_level = level_from.map_or(w.we(original).packed_level, |i| match w.as_aoe(i) {
        Some(aoe) => aoe.packed_level,
        None => w.we(i).packed_level,
    });
    let level = packed_level::level(packed_level::pack(from_level, &clone_row.rarity));
    let (x, y) = (inset(from_x, w.tile_map.width()), inset(from_y, w.tile_map.height()));
    let clone = character_entity::cloned(
        w,
        clone_row,
        format!("{original_name}_clone{made}"),
        side,
        x,
        y,
        level,
    );
    character_entity::mark_clone(w, clone, Some(original));
    let countdown = w.we(original).view.deploy_countdown;
    character_entity::enter_clone_setup_counted(w, clone, countdown, row.spawn_attach);
    let (dir_x, dir_y) = (w.we(original).view.dir_x, w.we(original).view.dir_y);
    w.we_mut(clone).view.dir_x = dir_x;
    w.we_mut(clone).view.dir_y = dir_y;
    let mut visits = Vec::new();
    for slot in [TARGETING_SLOT, MOVEMENT_SLOT] {
        if w.slot(clone).base().is_active(slot) {
            visits.push(slot);
        }
    }
    w.ch_mut(clone).set_start_on_admission();
    entity_holder::add_registered(w, clone);
    let tick = w.tick;
    let (original_id, clone_id) = (w.base_id(original), w.base_id(clone));
    let instigator_id = w.base_id(instigator.unwrap_or(original));
    w.events.cloned(tick, original_id, clone_id, instigator_id, &visits);
    buff_component::copy_from(w, clone, original);
    let holder = world_entity::action_holder(w, original);
    let runs: Vec<ActionRef> = action_holder::holder(w, holder)
        .map(|h| h.running.iter().map(|run| run.action).collect())
        .unwrap_or_default();
    for run in runs {
        let tree = w.tree(run.tree);
        if matches!(tree.get(run.id), Action::AirToGround(_)) {
            let clone_holder = world_entity::action_holder(w, clone);
            let cause = world_entity::action_holder(w, original);
            action_holder::schedule_caused(w, clone_holder, run, OWN_DELAY, false, Some(cause));
        }
    }
    character_entity::start_clone_move(w, clone, from_x, from_y, action);
    let state = w.we(original).view.state;
    if state != DASHING && state != ABILITY_FOLLOW_UP {
        character_entity::enter_clone_setup(w, original);
        character_entity::start_clone_move(w, original, from_x, from_y, action);
    }
    if row.spawn_attach {
        let riders = w.ch(original).riders.clone();
        for (i, rider) in riders.into_iter().enumerate() {
            let rider_clone = make_clone(w, rider, instigator, level_from, action);
            let angle = w.ch(rider).attach_angle;
            character_entity::attach_to(w, rider_clone, clone, angle);
            let tick = w.tick;
            let rider_clone_id = w.base_id(rider_clone);
            let index = i32::try_from(i).expect("few riders");
            w.events.rider_attached(tick, clone_id, rider_clone_id, index, angle);
        }
    }
    clone
}

pub fn clone_spawn(w: &mut BattleWorld, spawner: EntityRef, child: EntityRef) {
    if let Slot::AreaEffect(area) = w.slot(spawner) {
        if area.clone {
            character_entity::mark_clone(w, child, None);
        }
        return;
    }
    if !w.as_ch(spawner).is_some_and(|source| source.clone) {
        return;
    }
    character_entity::mark_clone(w, child, Some(spawner));
}

pub fn is_clone(w: &BattleWorld, source: EntityRef) -> bool {
    match w.slot(source) {
        Slot::Character(unit) => unit.clone,
        Slot::AreaEffect(area) => area.clone,
        _ => false,
    }
}
