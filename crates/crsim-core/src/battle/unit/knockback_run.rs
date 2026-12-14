//! A knockback's run on a character: the start's put-down, tags and counter, each step's tags,
//! the arc's height, the landing action and the finish.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance;
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::knockback::Knockback;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::r#move::movement_state::MovementState;

const STEP_MS: i32 = 50;
const AIR_UNTIL: i32 = 149;

#[derive(Clone, Debug, Default)]
pub struct KnockbackRun {
    /// The Knockback action.
    pub row: ActionRef,
    /// The CharacterEntity the run is on.
    pub unit: EntityRef,
    pub counter: i32,
    pub height: i32,
    /// The cause, kept only when the row passes it on.
    pub instigator: Option<EntityRef>,
    /// The tags construction adds to the not yet listed instance; the caller adds them to its
    /// instance.
    pub tags_at_start: i64,
}

fn columns(w: &BattleWorld, row: ActionRef) -> Knockback {
    match w.tree(row.tree).get(row.id) {
        Action::Knockback(a) => a.clone(),
        _ => unreachable!("a KnockbackRun's action is a Knockback"),
    }
}

/// A unit following a removed building: libg's start (0x12df6b0) and update (0x12df794) test only state 7, so
/// 17.456 knocks it like any unit; 16.635 refuses it, not modelled.
fn refuses_follower(w: &BattleWorld, state: i32) -> bool {
    state == grid_entity_state::FOLLOWING_REMOVED_BUILDING && !client_17_456::plays(w.records().tables().version())
}

impl KnockbackRun {
    /// Gotcha: construction adds the abilityPostponed tag to the not yet listed instance
    /// (`tags_at_start`).
    pub fn new(
        w: &mut BattleWorld,
        row: ActionRef,
        unit: EntityRef,
        phase: i32,
        instigator: Option<EntityRef>,
    ) -> Self {
        let knock = columns(w, row);
        let state = w.ch(unit).entity.view.state;
        // A unit following a removed building, which the knock's own code does not test, and a unit in
        // a jump or a dash with a height but no movement component, which the put-down below would
        // leave in the air, are held by no reference. A unit dashing under a row with no jump height (a
        // Golden Knight's or a Bandit's dash) is knocked as it is: the put-down does nothing for it,
        // the knock's own code tests no dash, and its dash goes on under the knock's tags and arc.
        let in_the_air = w.in_the_air(unit);
        if refuses_follower(w, state)
            || (in_the_air && !w.ch(unit).entity.has_movement_component())
        {
            crate::refuse!(
                "{} knocks {} in state {}, not modelled",
                name_of(w, row),
                w.ch(unit).entity.name(),
                state
            );
        }
        // The cause is kept from the start, for the landing action that takes it.
        let kept = if knock.pass_instigator { instigator } else { None };
        if knock.pass_instigator && instigator.is_none() {
            crate::refuse!(
                "{} passes its cause on to its landing action but has none, not modelled",
                name_of(w, row)
            );
        }
        // A unit already switching lanes is not knocked in the standard game (the run finishes as it
        // starts); no recorded battle reaches it, so it is refused.
        if state == grid_entity_state::INGAME_PATHFIND {
            crate::refuse!(
                "{} knocks {} as it switches lanes, which no reference holds",
                name_of(w, row),
                w.ch(unit).entity.name()
            );
        }
        // The put-down a hook and a capture's completed drag give, before the run's tags.
        w.stop_jump_or_dash(unit);
        let tags_at_start = w.ch(unit).entity.view.flag_bits.ability_postponed();
        let counter = knock.duration_ms;
        w.ch_mut(unit).entity.start_layering();
        let raised = w.force_is_air() | w.ch(unit).entity.view.flag_bits.disable_physical();
        w.ch_mut(unit).entity.raise_watched(raised);
        let id = w.base_id(unit);
        let cause = instigator.map(|e| w.base_id(e));
        w.events.knockback_started(w.tick, id, &knock.row.name, phase, cause, counter);
        KnockbackRun { row, unit, counter, height: 0, instigator: kept, tags_at_start }
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let knock = columns(w, self.row);
        let before = self.counter;
        let mut tags = w.ch(self.unit).entity.view.flag_bits.disable_physical();
        if self.counter > AIR_UNTIL {
            tags |= w.force_is_air();
        }
        w.ch_mut(self.unit).entity.raise_watched(tags);
        let moving = w.ch(self.unit).entity.has_movement_component();
        // A unit that tracks a charge has it reset on every update, the landing one too.
        if moving && movement(w, self.unit).charge_progress != MovementState::CHARGE_INACTIVE {
            character_entity::reset_charge(w, self.unit);
        }
        // A unit that has begun switching lanes in the air ends the run here: its pushback in flight
        // stopped, no height pushed, no landing and its counter left as it is.
        if w.ch(self.unit).entity.view.state == grid_entity_state::INGAME_PATHFIND {
            if moving {
                movement_mut(w, self.unit).stop_pushback();
            }
            action_instance::finish_base(w, holder, serial);
            let id = w.base_id(self.unit);
            w.events.knockback_stepped(w.tick, id, before, self.counter, self.height, tags, true);
            return;
        }
        if refuses_follower(w, w.ch(self.unit).entity.view.state) {
            crate::refuse!(
                "{} knocks {} following a removed building, not modelled",
                knock.row.name,
                w.ch(self.unit).entity.name()
            );
        }
        // libg Knockback_update 0x12df794 pushes the arc on any object; 16.635 only on a mover.
        if (moving || client_17_456::plays(w.records().tables().version())) && knock.height >= 1 {
            self.height = arc(knock.duration_ms, knock.height, self.counter, self.height);
            w.ch_mut(self.unit).entity.push_height(self.height, self.height);
        }
        if self.counter <= 0 {
            if moving {
                w.ch_mut(self.unit).reset_route();
            }
            // On the ground, the landing action runs on the unit: the kept cause as its cause, or the
            // unit itself.
            if knock.landing_action.is_some() && world_entity::layer_ground(w, self.unit) {
                self.land(w, holder, serial);
            }
            action_instance::finish_base(w, holder, serial);
        }
        self.counter -= STEP_MS;
        let finished = action_instance::listed(w, holder, serial).finished;
        let id = w.base_id(self.unit);
        w.events.knockback_stepped(w.tick, id, before, self.counter, self.height, tags, finished);
    }

    pub fn land(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        let knock = columns(w, self.row);
        let cause = if knock.pass_instigator { self.instigator.expect("a kept cause") } else { self.unit };
        let landing = knock.landing_action.as_deref().expect("a landing action");
        let action = world_entity::build_action(w, self.unit, landing);
        let unit_holder = world_entity::action_holder(w, self.unit);
        let cause_holder = world_entity::action_holder(w, cause);
        action_holder::schedule_caused(w, unit_holder, action, OWN_DELAY, false, Some(cause_holder));
    }
}

fn movement(w: &BattleWorld, unit: EntityRef) -> &MovementState {
    &w.ch(unit).unit.as_ref().expect("a unit with a movement component").movement
}

fn movement_mut(w: &mut BattleWorld, unit: EntityRef) -> &mut MovementState {
    &mut w.ch_mut(unit).unit.as_mut().expect("a unit with a movement component").movement
}

pub fn arc(duration: i32, top: i32, counter: i32, previous: i32) -> i32 {
    let half = duration / 2;
    let den = if half > 1 { half } else { 1 };
    let steps = ((u64::from(den as u32) * 0x51eb851f) >> 36) as i32;
    let per = if steps == 0 {
        0
    } else {
        (u64::from(top as u32) / u64::from(steps as u32)) as i32
    };
    let step = if den >= counter {
        let q = (den - counter) * 100 / den;
        divide_by_100((q * 2 + 10) * per, 0xae147ae1_u32 as i32)
    } else {
        let q = (duration - counter) * 100 / den;
        divide_by_100((190 - q * 2) * per, 0x51eb851f)
    };
    step + previous
}

fn divide_by_100(x: i32, magic: i32) -> i32 {
    let product = i64::from(x) * i64::from(magic);
    ((product >> 37) + ((product as u64) >> 63) as i64) as i32
}

#[cfg(test)]
mod tests {
    use super::arc;

    #[test]
    fn the_knocks_arc() {
        let heights = [
            1900, 3600, 5100, 6400, 7500, 8400, 9100, 9600, 9900, 10000, 9900, 9600, 9100, 8400, 7500, 6400,
            5100, 3600, 1900, 0, -2100,
        ];
        let mut height = 0;
        for (i, &expected) in heights.iter().enumerate() {
            height = arc(1000, 10000, 1000 - 50 * i as i32, height);
            assert_eq!(height, expected, "step {i}");
        }
        assert_eq!(arc(700, 1000, 700, 0), 269);
        assert_eq!(arc(700, 1000, 350, 1000), 986);
        assert_eq!(arc(700, 1000, 0, 100), -198);
    }
}
