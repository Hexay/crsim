//! Direct deploys, placed area effects, action owners and
//! scheduled actions outside the card plays.

use std::sync::Arc;

use crsim_tables::Refusal;

use crate::battle::action::action_holder;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::battle::Battle;
use crate::battle::entity_holder;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::action_owner_entity::ActionOwnerEntity;
use crate::battle::unit::character_entity;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid_entities::EntityRef;

use super::super::battle_world::{BattleWorld, Slot};
use super::Standard1v1Battle;
use super::commands::{PlayBook, StandardCommand};

/// The handle the next slot takes, for a constructor that is handed it before the slot exists.
pub(super) fn next_ref(world: &BattleWorld) -> EntityRef {
    EntityRef(u32::try_from(world.slots.len()).expect("arena below u32::MAX"))
}

impl Standard1v1Battle {
    #[allow(clippy::too_many_arguments)]
    pub fn deploy(&mut self, tick: i32, data: Arc<UnitData>, level: i32, side: i32, x: i32, y: i32) -> EntityRef {
        let name = data.name.clone();
        self.deploy_named(tick, data, level, side, x, y, &name)
    }

    /// Makes the character as it queues the command; it joins the holder when the command runs.
    #[allow(clippy::too_many_arguments)]
    pub fn deploy_named(
        &mut self,
        tick: i32,
        data: Arc<UnitData>,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) -> EntityRef {
        if data.spawn_attach {
            std::panic::panic_any(Refusal::new(format!(
                "{} makes its riders as a card play sets it deploying; play it by its card",
                data.name
            )));
        }
        let character = character_entity::construct(&mut self.world, data, name.to_owned(), side, x, y, level);
        self.world.ch_mut(character).entity.cast_id = self.book.next_own_cast_id;
        self.book.next_own_cast_id -= 1;
        self.battle.queue(tick, StandardCommand::Deploy { character });
        character
    }

    #[allow(clippy::too_many_arguments)]
    pub fn place_area_effect(&mut self, tick: i32, row: &str, level: i32, side: i32, x: i32, y: i32, name: &str) {
        let command = StandardCommand::PlaceAreaEffect { row: row.to_owned(), level, side, x, y, name: name.to_owned() };
        self.battle.queue(tick, command);
    }

    pub fn add_action_owner(&mut self, name: &str, side: i32, x: i32, y: i32, packed_level: i32) -> EntityRef {
        let me = next_ref(&self.world);
        let owner = ActionOwnerEntity::new(&self.world, me, name.to_owned(), side, x, y, packed_level);
        let owner = self.world.push(Slot::ActionOwner(Box::new(owner)));
        entity_holder::add(&mut self.world, owner);
        owner
    }

    pub fn schedule_action(&mut self, tick: i32, owner: EntityRef, action: ActionRef) {
        self.battle.queue(tick, StandardCommand::ScheduleAction { owner, action });
    }
}

impl PlayBook {
    pub(super) fn run_deploy<C>(&mut self, world: &mut BattleWorld, _target: &Battle<C>, character: EntityRef) {
        entity_holder::add(world, character);
        character_entity::start(world, character);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_place_area_effect<C>(
        &mut self,
        world: &mut BattleWorld,
        _target: &Battle<C>,
        row: &str,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        let data = thrown(world.records().area_effect(row));
        let packed = packed_level::from_level(level, &data.rarity);
        let area_effect =
            world.create_area_effect_unsourced(row, x, y, side, packed, Some(name), "placed");
        world.aoe_mut(area_effect).set_cast_id(self.next_own_cast_id);
        self.next_own_cast_id -= 1;
    }

    pub(super) fn run_schedule_action<C>(
        &mut self,
        world: &mut BattleWorld,
        _target: &Battle<C>,
        owner: EntityRef,
        action: ActionRef,
    ) {
        let holder = spawn_host::action_holder(world, owner);
        let instigator = spawn_host::action_holder(world, owner);
        action_holder::schedule_caused(world, holder, action, action_holder::OWN_DELAY, false, Some(instigator));
    }
}
