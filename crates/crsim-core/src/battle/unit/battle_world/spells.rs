//! Spell casts, mirrored and parallel projectiles.

use std::sync::Arc;

use super::{BattleWorld, Slot};
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::data::client_17_456;
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::entity_holder;
use crate::battle::projectile::projectile_chain::{ProjectileChain, ProjectileChainRef};
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::{self, ProjectileEntity};
use crate::battle::unit::world_entity::{build_action, thrown};
use crate::pathfinding::grid::tile_map::CELL_UNITS;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

impl BattleWorld {
    #[allow(clippy::too_many_arguments)]
    pub fn cast_spell(
        &mut self,
        card: &DeployCard,
        card_level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
        play: i32,
        cast_id: i32,
    ) {
        let mut area_effect = None;
        if let Some(row) = &card.area_effect {
            let made = self.create_area_effect(row, x, y, side, card_level, None, "cast", name);
            self.aoe_mut(made).set_cast_id(cast_id);
            area_effect = Some(made);
        }
        let mut first_projectile = None;
        if let Some(projectile) = &card.projectile {
            let data = self.cast_projectile_data(&card.name, projectile);
            let king = self.king_tower(side);
            let Some(king) = king else {
                panic!("side {side} has no king tower to cast from")
            };
            first_projectile =
                self.cast_projectiles(card, &data, king, card_level, side, x, y, play, cast_id);
        }
        if let Some(on_execute) = &card.on_execute_action {
            let cause = match (first_projectile, area_effect) {
                (Some(p), _) => Some(projectile_entity::action_holder(self, p)),
                (None, Some(a)) => Some(a),
                (None, None) => None,
            };
            let king = self.king_tower(side);
            let Some(king) = king else {
                panic!("side {side} has no king tower to run an action on")
            };
            // Gotcha: in 2v2 the king or the KingTowerMiddle as holder show the same.
            if let Some(cause) = cause {
                action_holder::holder_mut(self, king);
                let action = build_action(self, king, on_execute);
                action_holder::schedule_caused(self, king, action, OWN_DELAY, true, Some(cause));
            }
        }
    }

    pub fn cast_mirrored_extra_spell(
        &mut self,
        source: EntityRef,
        projectile_name: &str,
        action: &str,
    ) {
        let data = thrown(self.records().projectile(projectile_name));
        if !data.unmodelled_columns.is_empty() {
            crate::refuse!(
                "{} throws {}, which sets columns its impact does not model: [{}]",
                action,
                data.name,
                data.unmodelled_columns.join(", ")
            );
        }
        let (aim_x, aim_y) = self.source_aim(source);
        let side = self.proj(source).side;
        let projectile = self.spell_projectile(&data, side);
        let width = self.tile_map.width() * CELL_UNITS;
        projectile_entity::cast_mirrored(self, projectile, source, width - aim_x, aim_y);
        entity_holder::add(self, projectile);
        self.registration_pass(projectile);
    }

    pub fn shoot_projectiles_across(&mut self, source: EntityRef, action: ActionRef) {
        let tree = self.tree(action.tree);
        let Action::CreateParallelProjectiles(parallel) = tree.get(action.id) else {
            panic!("{} is not a CreateParallelProjectiles", tree.get(action.id).name())
        };
        let row = parallel.projectile.as_deref().expect("a parallel projectile row");
        let data = thrown(self.records().projectile(row));
        if !data.unmodelled_columns.is_empty() {
            crate::refuse!(
                "{} shoots {}, which sets columns its flight does not model: [{}]",
                parallel.row.name,
                data.name,
                data.unmodelled_columns.join(", ")
            );
        }
        let (aim_x, aim_y) = self.source_aim(source);
        let (source_x, source_y, side) = {
            let p = self.proj(source);
            (p.x, p.y, p.side)
        };
        let dx = aim_x - source_x;
        let dy = aim_y - source_y;
        let mut travel = [dx, dy];
        fixed_math::normalize(
            &mut travel,
            if data.projectile_range >= 1 {
                data.projectile_range
            } else {
                fixed_math::guarded_distance(dx, dy)
            },
        );
        let count = parallel.count;
        let spacing = parallel.distance / (count.max(2) - 1);
        let mut offset = -(parallel.distance / 2);
        for _ in 0..count {
            let mut across = [-dy, dx];
            fixed_math::normalize(&mut across, offset);
            let sx = source_x + across[0];
            let sy = source_y + across[1];
            let projectile = self.spell_projectile(&data, side);
            projectile_entity::launch_across(
                self,
                projectile,
                source,
                sx,
                sy,
                sx + travel[0],
                sy + travel[1],
            );
            entity_holder::add(self, projectile);
            // 17.456 0x119be38: the source is the context, so its buff copies copy on (0x12b93f4).
            if client_17_456::plays(self.records().tables().version()) {
                self.registration_pass_spawner(projectile, source);
            } else {
                self.registration_pass(projectile);
            }
            offset += spacing;
        }
    }

    pub fn length_squared(x: i32, y: i32) -> i32 {
        if !(-46340..=46340).contains(&x) || !(-46340..=46340).contains(&y) {
            return i32::MAX;
        }
        let sum = i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y);
        if sum > i64::from(i32::MAX) { i32::MAX } else { sum as i32 }
    }

    /// The point a source projectile aims at: its homing target's, else its own aim (shared by
    /// the mirrored and parallel casts).
    fn source_aim(&self, source: EntityRef) -> (i32, i32) {
        let p = self.proj(source);
        match p.target {
            Some(t) if p.data.homing => {
                let view = &self.we(t).view;
                (view.x, view.y)
            }
            _ => (p.aim_x, p.aim_y),
        }
    }

    /// `new ProjectileEntity(this, data, side)` put into a fresh slot (not yet in the holder).
    pub(super) fn spell_projectile(&mut self, data: &Arc<ProjectileData>, side: i32) -> EntityRef {
        let made = ProjectileEntity::new(self, data, side);
        self.push(Slot::Projectile(Box::new(made)))
    }

    /// `new ProjectileChain(..)`, shared by the chain's projectiles.
    pub(super) fn new_projectile_chain(&mut self, chain: ProjectileChain) -> ProjectileChainRef {
        let r = ProjectileChainRef(
            u32::try_from(self.projectile_chains.len()).expect("fewer than 2^32 chains"),
        );
        self.projectile_chains.push(chain);
        r
    }
}
