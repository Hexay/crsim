//! A collector of friendly troops: finds friends near its owner and buffs them by a projectile.
//! Its run: look, wait and claim, fire, through the owner's FriendCollecting.
//! Split: collect_friends/run.rs holds the run.

mod run;

pub use run::{cut, CollectFriendsRun};

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner as ao;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::ActionId;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub const CHANNEL: i32 = 1;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "CollectFriends$Columns",
    rename_all = "camelCase"
)]
pub struct Columns {
    pub cooldown_ms: i32,
    pub max_friendly_troops: i32,
    pub target_filter: Arc<GameObjectFilter>,
    pub distance_to_get_targets: i32,
    pub distance_to_buff: i32,
    pub distance_to_unbuff: i32,
    pub use_ability: bool,
    pub buff_delay_ms: i32,
    pub on_buff_action: Option<ActionId>,
    pub on_target_buff_action: Option<ActionId>,
    pub projectile: Arc<ProjectileData>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "CollectFriends", rename_all = "camelCase")]
pub struct CollectFriends {
    pub row: ActionRow,
    pub columns: Columns,
}

impl CollectFriends {
    pub fn new(row: ActionRow, columns: Columns) -> Self {
        CollectFriends { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let owner = ah::owner(w, holder).expect("an owned holder");
        let host = ao::friend_collecting(w, owner);
        let mut run = CollectFriendsRun::new(host);
        run.columns = Some(self.columns.clone());
        Some(ActionInstance::new(w, me, Run::CollectFriendsRun(Box::new(run))))
    }
}

