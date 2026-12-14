//! The world's death handler and death slot: killed hooks, rewards, the death's spawns, mana,
//! notices, projectiles and damage. A world-level component (`BattleWorld.deaths`).
//! Split: entity_deaths/slot.rs holds the death slot and its notices,
//! entity_deaths/areas.rs the death and dash landing areas.

mod areas;
mod slot;

use std::collections::BTreeSet;
use std::sync::Arc;

pub use areas::*;
pub use slot::*;

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::defaults;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::hit_queue;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;

/// The most victims a death's or a dash landing's area hits.
pub const DEATH_DAMAGE_LIMIT: i32 = 1000;

/// A `RunActionOnTroopDestroyed.Listener`: the listening run, by its holder and serial (the run
/// is compared by identity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DestroyedListener {
    pub owner: EntityRef,
    pub serial: u32,
}

#[derive(Clone, Debug, Default)]
pub struct EntityDeaths {
    /// In the order they started listening; the notice iterates a copy.
    pub destroyed_listeners: Vec<DestroyedListener>,
}

/// A record failure inside a step: a refusal stays one, anything else a plain panic.
fn built<T>(result: Built<T>) -> T {
    match result {
        Ok(value) => value,
        Err(Failure::Unsupported(refusal)) => std::panic::panic_any(refusal),
        Err(other) => panic!("{other}"),
    }
}

/// The action row `row` built over the owner's binding, adopted into the world.
fn build_action(w: &mut BattleWorld, row: &str, owner: EntityRef) -> ActionRef {
    let actions = w.actions.clone().expect("the world's action rows are loaded");
    let tree = built(actions.build(row, &w.binding(owner)));
    w.adopt(tree)
}

/// Adds `amount` to the side's king elixir; callers check the elixir is supplied (`ladder`).
fn king_elixir_add(w: &mut BattleWorld, side: i32, amount: i32) {
    let ladder = w.ladder.as_mut().expect("a match supplies the kings' elixir");
    let max_mana = ladder.max_mana();
    ladder.side_mut(side).add(amount, max_mana);
}

/// The kings' elixir is supplied and `side` is in 0..1, over the match's players (R1,
/// `LadderMatch::pays`).
fn pays(w: &BattleWorld, side: i32) -> bool {
    w.ladder.as_ref().is_some_and(|m| m.pays(side))
}

/// The `actionHolder()` of a WorldEntity, ProjectileEntity or AreaEffectEntity: the owner's handle,
/// its holder made on first use.
fn action_holder_of(w: &mut BattleWorld, owner: EntityRef) -> EntityRef {
    if w.as_we(owner).is_some() {
        return world_entity::action_holder(w, owner);
    }
    action_holder::holder_mut(w, owner);
    owner
}

pub fn entity_died(w: &mut BattleWorld, dying: EntityRef, attacker: Option<EntityRef>, killing_side: i32) {
    let data = w.we(dying).data.clone();
    death_slot(w, dying, &data);
    killed_done(w, dying, attacker);
    killed_hook(w, dying, attacker, &data, killing_side);
    death_reward(w, dying, &data, killing_side);
}

pub fn killed_done(w: &mut BattleWorld, dying: EntityRef, attacker: Option<EntityRef>) {
    hit_queue::reference_drop(w, attacker, dying, true);
    let hook = match attacker {
        Some(a) => match w.as_proj(a) {
            Some(projectile) => projectile.owner,
            None => Some(a),
        },
        None => None,
    };
    let Some(killer) = hook.filter(|&k| w.as_we(k).is_some() && k != dying) else {
        return;
    };
    let Some(action) = w.we(killer).data.on_killed_done_action.clone() else {
        return;
    };
    if !w.holder.has_pending_pass_ahead() {
        crate::refuse!(
            "{} killed after the tick's last pending pass, where its killed-done action would \
             wait; such a kill is not established",
            w.we(killer).name()
        );
    }
    let in_pending_pass = w.holder.is_in_pending_pass();
    let (tick, killer_id, dying_id) = (w.tick(), w.base_id(killer), w.base_id(dying));
    w.events.killed_done_scheduled(tick, killer_id, dying_id, &action, in_pending_pass);
    let holder = world_entity::action_holder(w, killer);
    let row = build_action(w, &action, killer);
    let cause = world_entity::action_holder(w, dying);
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(cause));
}

pub fn death_reward(w: &mut BattleWorld, dying: EntityRef, data: &UnitData, killing_side: i32) {
    let amount = data.mana_on_death_for_opponent * 10;
    if amount < 1 || !pays(w, killing_side) {
        return;
    }
    king_elixir_add(w, killing_side, amount);
    let (tick, id) = (w.tick(), w.base_id(dying));
    w.events.death_elixir_paid(tick, id, killing_side, amount);
}

pub fn killed_hook(
    w: &mut BattleWorld,
    dying: EntityRef,
    attacker: Option<EntityRef>,
    data: &UnitData,
    killing_side: i32,
) {
    let Some(on_killed) = data.on_killed_action.as_deref() else {
        return;
    };
    if killing_side == -1 {
        return;
    }
    let mut killed = match attacker {
        None => Some(build_action(w, on_killed, dying)),
        Some(_) => None,
    };
    let reads_side_alone = |w: &BattleWorld, r: ActionRef| defaults::reads_side_alone_cause(&w.tree(r.tree), r.id);
    let (cause, side) = if killed.is_some() && !chain_reads(w, killed, reads_side_alone) {
        (None, killing_side)
    } else {
        let kind = attacker.map(|a| match w.slot(a) {
            Slot::Tower(_) | Slot::Character(_) => (a, Ok(w.we(a).side())),
            Slot::Projectile(p) => (a, Ok(p.side)),
            Slot::AreaEffect(area) => (a, Ok(area.side)),
            other => (a, Err(other.class_name())),
        });
        match kind {
            Some((a, Ok(side))) => (Some(action_holder_of(w, a)), side),
            None => crate::refuse!(
                "{} died with no attacker and its killed action reads its cause, which would be a \
                 side alone, not modelled",
                w.we(dying).name()
            ),
            Some((_, Err(class))) => crate::refuse!(
                "{} was killed by {}, whose cause its killed action would read, not modelled",
                w.we(dying).name(),
                class
            ),
        }
    };
    if attacker == Some(dying) && side == killing_side {
        return;
    }
    if !w.holder.has_pending_pass_ahead() {
        crate::refuse!(
            "{} died after the tick's last pending pass, where its death hooks would leave with \
             it; such a death is not established",
            w.we(dying).name()
        );
    }
    let hooks = [on_killed.to_owned()];
    let in_pending_pass = w.holder.is_in_pending_pass();
    let (tick, id, attacker_id) = (w.tick(), w.base_id(dying), attacker.map(|a| w.base_id(a)));
    w.events.death_hooks_scheduled(tick, id, attacker_id, side, &hooks, in_pending_pass);
    let killed = match killed.take() {
        Some(k) => k,
        None => build_action(w, on_killed, dying),
    };
    let holder = world_entity::action_holder(w, dying);
    action_holder::schedule_caused(w, holder, killed, OWN_DELAY, false, cause);
}

/// The identity set of asked actions is ActionRef equality.
pub fn chain_reads(
    w: &BattleWorld,
    action: Option<ActionRef>,
    reads: impl Fn(&BattleWorld, ActionRef) -> bool,
) -> bool {
    let mut asked = BTreeSet::new();
    let mut step = action;
    while let Some(current) = step {
        if !asked.insert(current) {
            break;
        }
        if reads(w, current) {
            return true;
        }
        step = defaults::next_action(&w.tree(current.tree), current.id).map(|id| ActionRef::new(current.tree, id));
    }
    false
}

pub fn slot_death_action(w: &mut BattleWorld, dying: EntityRef, data: &UnitData) {
    let on_death = data.on_death_action.clone().expect("the death slot checked the row's death action");
    let hooks = [on_death.clone()];
    let in_pending_pass = w.holder.is_in_pending_pass();
    let (tick, id, side) = (w.tick(), w.base_id(dying), w.we(dying).side());
    w.events.death_hooks_scheduled(tick, id, Some(id), side, &hooks, in_pending_pass);
    let holder = world_entity::action_holder(w, dying);
    let row = build_action(w, &on_death, dying);
    let cause = world_entity::action_holder(w, dying);
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(cause));
}

pub fn death_at_removal(w: &mut BattleWorld, dying: EntityRef) {
    let (tick, id) = (w.tick(), w.base_id(dying));
    w.events.died_at_removal(tick, id);
    let data = w.we(dying).data.clone();
    death_slot(w, dying, &data);
}

pub fn decay_death(w: &mut BattleWorld, dying: EntityRef, hit_points_before: i32) {
    let data = w.we(dying).data.clone();
    let (tick, id) = (w.tick(), w.base_id(dying));
    w.events.decay_died(tick, id, hit_points_before);
    if let Some(name) = &data.on_lifetime_expired_action {
        let row = world_entity::build_action(w, dying, name);
        let holder = world_entity::action_holder(w, dying);
        action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(holder));
    }
    death_slot(w, dying, &data);
}

pub fn parent_left(w: &mut BattleWorld, rider: EntityRef, parent: EntityRef) {
    if w.we(parent).data.death_inherit_ignore_list {
        crate::refuse!(
            "{} lets its riders go under an inherited ignore list, which is not held",
            w.we(parent).name()
        );
    }
    let (tick, rider_id, parent_id) = (w.tick(), w.base_id(rider), w.base_id(parent));
    w.events.parent_left(tick, rider_id, parent_id);
    let data: Arc<UnitData> = w.we(rider).data.clone();
    death_slot(w, rider, &data);
}
