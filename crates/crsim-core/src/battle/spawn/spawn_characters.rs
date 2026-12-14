//! A character spawn row's action and its start through SpawnPerform (`me` is the action's ref).

use std::sync::Arc;

use serde::Serialize;

use super::spawn_host::{self, SpawnObjectValues};
use super::spawn_object::SpawnObject;
use super::spawn_perform::{self, AfterSpawnCall, AfterSpawnKind, PerformWorld, PlacementSearch};
use super::spawn_row::SpawnRow;
use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::row_action;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{character_entity, character_spawns, world_entity};
use crate::battle::unit::unit_data::UnitData;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SpawnCharacters", rename_all = "camelCase")]
pub struct SpawnCharacters {
    pub row: ActionRow,
    pub spawn: SpawnRow,
}

/// The world as SpawnPerform reaches it: the owner's building placement for the row's child (None
/// when the row does not search) and the expressions.
struct WorldPerform<'a> {
    w: &'a mut BattleWorld,
    owner: EntityRef,
    placement: Option<Arc<UnitData>>,
}

impl PerformWorld for WorldPerform<'_> {
    fn place(&mut self, x: i32, y: i32) -> Vec<i32> {
        let child = self.placement.as_ref().expect("NullPointer: no placement search");
        spawn_host::building_placement(self.w, self.owner, child).place(x, y)
    }

    fn get_as_int(&mut self, expression: &IntSupplier) -> i32 {
        expression.get_as_int(self.w)
    }
}

impl SpawnCharacters {
    pub fn new(row: ActionRow, spawn: SpawnRow) -> Self {
        SpawnCharacters { row, spawn }
    }

    pub fn reads_cause(&self) -> bool {
        !self.spawn.parent_go_as_source
    }

    /// The :57
    /// overload passes a null instigator. No context overload: BattleAction's default drops it.
    /// Every slot is a SpawnHost, so the "cannot spawn" refusals never fire.
    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = holder;
        let cause = instigator;
        crate::trace!(w, "ActionSpawn_execute", w.base_id(holder), w.tree(me.tree).get(me.id).name(), instigator.map(|i| w.base_id(i)));
        let libg = client_17_456::plays(w.records().tables().version());
        // 17.456 ShareContext (libg 0x11c1b74): with a board, the on-spawned action waits for the spawn's end.
        let shared = context.filter(|_| libg);
        // A row that validates its point as a building's asks its owner for the placement, for the
        // row it spawns: the point is kept when it is free; a blocked one is searched over the next
        // rows of its column toward the side's own end.
        let placement = if self.spawn.validate_placement_as_building {
            // The search runs here so its refusal for a host that cannot place comes first.
            spawn_host::building_placement(w, owner, &self.spawn.spawn_data);
            Some(self.spawn.spawn_data.clone())
        } else {
            None
        };
        let owner_values = SpawnObjectValues::of(w, owner);
        let cause_values = cause.map(|c| SpawnObjectValues::of(w, c));
        // Gotcha: native 2v2 places by team.
        let two_versus_two = w.team_vs_team();
        let arguments = spawn_perform::arguments(
            me,
            &self.spawn,
            &owner_values,
            cause_values.as_ref().map(|c| c as &dyn SpawnObject),
            shared.is_some(),
            two_versus_two,
            &mut WorldPerform { w, owner, placement },
        );
        let Some(source) = arguments.source else {
            crate::refuse!("{} has no source to spawn from", row_action::name(&self.row))
        };
        let champion = arguments.configuration.champion;
        let source_values = SpawnObjectValues::of(w, source);
        let unmodelled: Vec<AfterSpawnCall> = spawn_perform::after_spawn(
            &self.spawn,
            Some(&source_values),
            shared.is_some(),
            champion,
            arguments.count.max(0),
        )
        .into_iter()
        .filter(|call| match call.kind {
            AfterSpawnKind::GroupLink | AfterSpawnKind::Champion | AfterSpawnKind::Schedule => false,
            AfterSpawnKind::Clone => !libg,
        })
        .collect();
        if !unmodelled.is_empty() {
            let list: Vec<String> = unmodelled.iter().map(ToString::to_string).collect();
            crate::refuse!(
                "{} would make calls after the spawn, which are not modelled: [{}]",
                row_action::name(&self.row),
                list.join(", ")
            );
        }
        let children = spawn_host::spawn_characters(w, source, &arguments);
        // libg's spawn 0x12b0aac marks each SpawnAsClone child itself (0x12a8f7c(child, 1, null)), before the rest.
        if libg && self.spawn.spawn_as_clone {
            for &child in &children {
                character_entity::mark_clone(w, child, None);
            }
        }
        // libg 0x11c1b74 -> 0x13025c4: each child takes its context's deploy index (ActionContext_deployIndex
        // 0x12adca0, a projectile's too), so a champion spawn is followed apart from an earlier one.
        let context_index = w.as_ch(source).map(|c| c.deploy_index).or_else(|| w.as_proj(source).map(|p| p.deploy_index));
        if libg && let Some(index) = context_index {
            for &child in &children {
                if w.as_ch(child).is_some() {
                    w.ch_mut(child).deploy_index = index;
                }
            }
        }
        // Its cast id likewise (ActionContext_castId 0x12adc80 -> SpawnRequest_create 0x12b053c): 223401.
        let cast_id = spawn_host::cast_id(w, source);        if libg && cast_id != spawn_host::UNMODELLED_CAST_ID {
            for &child in &children {
                if w.as_we(child).is_some() {
                    w.we_mut(child).cast_id = cast_id;
                }
            }
        }
        // The calls after the spawn run over the children it made, once every one is in the battle.
        let source_values = SpawnObjectValues::of(w, source);
        for call in spawn_perform::after_spawn(
            &self.spawn,
            Some(&source_values),
            shared.is_some(),
            champion,
            children.len() as i32,
        ) {
            let child = children[call.child as usize];
            match call.kind {
                AfterSpawnKind::GroupLink => spawn_host::link_into_group(w, source, child),
                AfterSpawnKind::Schedule => self.schedule_shared(w, me, child, shared),
                AfterSpawnKind::Champion => spawn_host::hand_over_champion(w, source, child),
                AfterSpawnKind::Clone => {}
            }
        }
        None
    }

    /// libg ActionHolder_schedule 0x129e680 on the child: itself the cause, the own delay, the shared board.
    fn schedule_shared(&self, w: &mut BattleWorld, me: ActionRef, child: EntityRef, context: Option<ContextRef>) {
        let Some(id) = self.spawn.action_to_run_on_spawned else {
            return;
        };
        let action = character_spawns::on_spawned_action(w, child, me.sibling(id));
        let holder = world_entity::action_holder(w, child);
        action_holder::schedule_with_context(w, holder, action, OWN_DELAY, false, Some(holder), context);
    }
}
