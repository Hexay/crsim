//! A projectile spawn row of either class: its projectile, start height and offset, aim, source
//! and context target; its start (`me` is the action's ref).
use serde::Serialize;

use super::spawn_host;
use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::row_action;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::functions::IntSupplier;
use crate::battle::data::client_17_456;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SpawnProjectile", rename_all = "camelCase")]
pub struct SpawnProjectile {
    pub row: ActionRow,
    pub projectile: String,
    pub start_height: i32,
    pub aim_x: Option<IntSupplier>,
    pub aim_y: Option<IntSupplier>,
    pub spawn_class: bool,
    pub parent_go_as_source: bool,
    pub context_target_key: Option<i32>,
    pub use_scratch: bool,
    pub start_offset: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_x: Option<IntSupplier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_y: Option<IntSupplier>,
}

impl SpawnProjectile {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        row: ActionRow,
        projectile: String,
        start_height: i32,
        aim_x: Option<IntSupplier>,
        aim_y: Option<IntSupplier>,
        spawn_class: bool,
        parent_go_as_source: bool,
        context_target_key: Option<i32>,
        use_scratch: bool,
        start_offset: i32,
    ) -> Self {
        SpawnProjectile {
            row,
            projectile,
            start_height,
            aim_x,
            aim_y,
            spawn_class,
            parent_go_as_source,
            context_target_key,
            use_scratch,
            start_offset,
            start_x: None,
            start_y: None,
        }
    }

    /// A location row's start expressions; a missing one starts at the holder's coordinate.
    pub fn with_start(mut self, start_x: Option<IntSupplier>, start_y: Option<IntSupplier>) -> Self {
        self.start_x = start_x;
        self.start_y = start_y;
        self
    }

    /// `readsCause()`: the cause is the source without ParentGOAsSource.
    pub fn reads_cause(&self) -> bool {
        !self.parent_go_as_source
    }

    /// The :149/:154 overloads pass null for the missing arguments. Every slot is
    /// a SpawnHost, so the "cannot spawn" refusal never fires.
    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let mut owner = holder;
        let name = row_action::name(&self.row);
        // Without ParentGOAsSource the source is the cause. Its reference is made from the cause as
        // the owner's is made from the owner, so a cause that is the owner launches as the owner.
        if !self.parent_go_as_source
            && let Some(cause) = instigator.filter(|&c| c != holder && self.projectile_cause(w, c))
        {
            let phase = action_holder::pass_phase(w, holder);
            self.launch_from_cause(w, cause, name, phase);
            return None;
        }
        if !self.parent_go_as_source && instigator != Some(holder) {
            // libg drops a queued action whose source left unless AbortIfInstigatorDies is off; then it reads null.
            if instigator.is_some_and(|c| matches!(w.slot(c), Slot::Projectile(_))) {
                crate::refuse!("{name} spawns a projectile from a projectile cause that has left the battle, not modelled");
            }
            let Some(cause) = instigator.filter(|&c| self.arena_cause(w, c)) else {
                crate::refuse!(
                    "{name} spawns a projectile from a cause other than its owner, which is not modelled"
                );
            };
            owner = cause;
        }
        // The context target: the id the board holds under the name's key, -1 for none.
        let mut target_id = None;
        if let (Some(key), Some(context)) = (self.context_target_key, context) {
            let held = w.context(context).read_board(self.use_scratch, key);
            if let Some(held) = held
                && held != -1
            {
                target_id = Some(held);
            }
        }
        let phase = action_holder::pass_phase(w, holder);
        let start = [self.start_x.as_ref().map(|e| e.get_as_int(w)), self.start_y.as_ref().map(|e| e.get_as_int(w))];
        spawn_host::spawn_projectile(
            w,
            owner,
            name,
            &self.projectile,
            self.start_height,
            self.aim_x.as_ref(),
            self.aim_y.as_ref(),
            self.spawn_class,
            self.context_target_key.is_some(),
            target_id,
            self.start_offset,
            phase,
            start,
        );
        None
    }

    /// 17.456 only: a projectile cause still in the battle (GoblinMachine_crazy_2's rocket), or one waiting to be
    /// admitted (Bowler_crazy_1's ball), is the source.
    fn projectile_cause(&self, w: &BattleWorld, cause: EntityRef) -> bool {
        client_17_456::plays(w.records().tables().version())
            && matches!(w.slot(cause), Slot::Projectile(_))
            && w.live_or_queued(w.base_id(cause)).is_some()
    }

    /// 17.456 only: a live character or tower cause (Balloon_crazy_2's trooper) is the source, as the owner
    /// would be.
    fn arena_cause(&self, w: &BattleWorld, cause: EntityRef) -> bool {
        client_17_456::plays(w.records().tables().version())
            && matches!(w.slot(cause), Slot::Character(_) | Slot::Tower(_))
            && w.live_object(w.base_id(cause)).is_some()
    }

    /// libg ActionSpawn_execute (0x11c1b74) without ParentGOAsSource takes the cause's reference;
    /// ActionSpawn_spawnProjectiles starts at its x/y (vt+0x148/0x150) and, for ActionSpawn, its z (vt+0x158).
    fn launch_from_cause(&self, w: &mut BattleWorld, cause: EntityRef, name: &str, phase: i32) {
        if self.context_target_key.is_some() {
            crate::refuse!("{name} spawns a projectile from its cause at a context target, which is not modelled");
        }
        let (x, y, z) = {
            let p = w.proj(cause);
            (p.x, p.y, p.z)
        };
        let start_height = self.start_height + if self.spawn_class { z } else { 0 };
        let start = match (&self.start_x, &self.start_y) {
            (None, None) => [Some(x), Some(y)],
            _ => crate::refuse!("{name} spawns a projectile from its cause at a start expression, which is not modelled"),
        };
        spawn_host::spawn_projectile(
            w,
            cause,
            name,
            &self.projectile,
            start_height,
            self.aim_x.as_ref(),
            self.aim_y.as_ref(),
            self.spawn_class,
            false,
            None,
            self.start_offset,
            phase,
            start,
        );
    }
}
