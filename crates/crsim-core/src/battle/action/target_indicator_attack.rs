//! A target indicator attack: its clock, ring, signal, projectile, start, stop tags and the two
//! actions it runs on its owner; its run, Fields and the Event records the host logs.
//! Split: target_indicator_attack/run.rs holds the Run.

mod run;

pub use run::TargetIndicatorAttackRun;

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder as ah;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_owner::{self as ao, name_of};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::ActionId;
use crate::battle::action::target_indicator_host as host;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

pub const NONE: i32 = -1;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "TargetIndicatorAttack$Columns",
    rename_all = "camelCase"
)]
pub struct TargetIndicatorAttackColumns {
    pub load_time_ms: i32,
    pub attack_delay_ms: i32,
    pub attack_cooldown_ms: i32,
    pub range: i32,
    pub minimum_range: i32,
    pub target_filter: Arc<GameObjectFilter>,
    #[serde(rename = "targetAoE")]
    pub target_aoe: String,
    pub projectile: String,
    pub projectile_start_z: i32,
    pub look_offset: i32,
    pub stop_tags: i64,
    pub target_start_indication_action: Option<ActionId>,
    pub on_projectile_shoot_action: Option<ActionId>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "TargetIndicatorAttack",
    rename_all = "camelCase"
)]
pub struct TargetIndicatorAttack {
    pub row: ActionRow,
    pub columns: TargetIndicatorAttackColumns,
}

impl TargetIndicatorAttack {
    pub fn new(row: ActionRow, columns: TargetIndicatorAttackColumns) -> Self {
        TargetIndicatorAttack { row, columns }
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
        let host = ao::target_indicator_host(w, owner);
        let action = name_of(w, me);
        let phase = ah::pass_phase(w, holder);
        host::log(w, host, TargetIndicatorAttackEvent::Started { action, phase });
        let run = TargetIndicatorAttackRun::new(host);
        Some(ActionInstance::new(w, me, Run::TargetIndicatorAttackRun(Box::new(run))))
    }
}

const STEP_MS: i32 = 50;

/// `TargetIndicatorAttack.Fields`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetIndicatorAttackFields {
    pub load_ms: i32,
    pub cooldown_ms: i32,
    pub times_ms: Vec<i32>,
    pub signals: Vec<i32>,
    pub projectiles: Vec<i32>,
    pub stop_tags: bool,
}

/// `TargetIndicatorAttack.Event` and its records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetIndicatorAttackEvent {
    Started {
        action: String,
        phase: i32,
    },
    Found {
        listed: Vec<i32>,
        found: i32,
    },
    Signalled {
        target: i32,
        signal: i32,
        x: i32,
        y: i32,
        packed_level: i32,
    },
    Shot {
        projectile: i32,
        signal: i32,
        x: i32,
        y: i32,
        z: i32,
        aim_x: i32,
        aim_y: i32,
        packed_level: i32,
        facing_x: i32,
        facing_y: i32,
    },
    SignalEnded {
        signal: i32,
    },
    Stepped {
        before: TargetIndicatorAttackFields,
        calls: Vec<String>,
        after: TargetIndicatorAttackFields,
    },
    Stopped {
        calls: Vec<String>,
        after: TargetIndicatorAttackFields,
    },
}
