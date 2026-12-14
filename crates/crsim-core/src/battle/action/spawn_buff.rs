//! A buff spawn: the buff row, its time, whether the owner is the source and whether the source
//! is the buff's parent.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "SpawnBuff", rename_all = "camelCase")]
pub struct SpawnBuff {
    pub row: ActionRow,
    pub buff: String,
    pub spawn_time_ms: i32,
    pub parent_go_as_source: bool,
    pub source_as_parent: bool,
}

impl SpawnBuff {
    pub fn new(
        row: ActionRow,
        buff: String,
        spawn_time_ms: i32,
        parent_go_as_source: bool,
        source_as_parent: bool,
    ) -> Self {
        SpawnBuff {
            row,
            buff,
            spawn_time_ms,
            parent_go_as_source,
            source_as_parent,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        _me: ActionRef,
        holder: EntityRef,
        instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = action_holder::owner(w, holder);
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        let source = match cause {
            Some(c) if !self.parent_go_as_source => Some(c),
            _ => owner,
        };
        let owner = owner.expect("SpawnBuff runs on an owner");
        action_owner::spawn_buff_parented(
            w,
            owner,
            &self.row.name,
            &self.buff,
            self.spawn_time_ms,
            source,
            self.source_as_parent,
        );
        None
    }
}
