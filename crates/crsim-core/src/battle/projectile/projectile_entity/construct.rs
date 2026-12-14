//! The unlaunched projectile, every field at its default.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::ProjectileEntity;
use crate::battle::battle_entity::{BattleEntity, KIND_PROJECTILE};
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::spawn::spawn_host::UNMODELLED_CAST_ID;
use crate::battle::unit::battle_world::BattleWorld;

impl ProjectileEntity {
    pub fn new(_w: &mut BattleWorld, data: &Arc<ProjectileData>, side: i32) -> Self {
        ProjectileEntity {
            base: BattleEntity::new(KIND_PROJECTILE),
            data: data.clone(),
            side,
            deflections: 0,
            group: None,
            owner: None,
            deploy_index: -1,
            cast_id: UNMODELLED_CAST_ID,
            variables: BTreeMap::new(),
            owner_id: 0,
            root: None,
            area_launcher: None,
            target: None,
            area_target: None,
            homing_target: None,
            homing_time_ms: 0,
            x: 0,
            y: 0,
            z: 0,
            start_x: 0,
            start_y: 0,
            start_z: 0,
            aim_x: 0,
            aim_y: 0,
            aim_z: 0,
            packed_level: 0,
            facing: 0,
            released: false,
            hooked: false,
            target_held_in_flight: false,
            first_visit: true,
            delay_ms: 0,
            speed_override: 0,
            hit_ids: Vec::new(),
            on_hit_ids: Vec::new(),
            chained_hits: 0,
            spawn_chain: 0,
            chain_projectile: None,
            group_id: 0,
            spawned_by_impact: false,
            impact_parent: None,
            chain: None,
            ring_x: 0,
            ring_y: 0,
            pingpong_time_ms: 0,
            pingpong_distance: 0,
            pingpong_step_ms: 0,
            action_holder: None,
            clone: false,
            pending_registered: false,
        }
    }
}
