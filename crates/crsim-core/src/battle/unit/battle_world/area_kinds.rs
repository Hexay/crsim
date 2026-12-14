//! Barrage, cannon, ghost, container and indicator areas, signal launches.
//! Also holds areas.rs's overflow: actionProjectile and readsLaunchTarget.

use std::sync::Arc;

use super::{BattleWorld, Slot};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::functions::IntSupplier;
use crate::battle::data::client_17_456;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::{self, ProjectileEntity};
use crate::battle::projectile::projectile_launcher;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::state::state_queries::TICK_MS;

impl BattleWorld {
    pub fn barrage_area_effect(&mut self, owner: EntityRef, row: &str, x: i32, y: i32) -> EntityRef {
        let (side, level, name) = self.character_args(owner);
        let area_effect =
            self.create_area_effect_parented(row, x, y, side, level, None, "barrage", &name, None, None);
        let cast_id = spawn_host::cast_id(self, owner);
        self.aoe_mut(area_effect).set_cast_id(cast_id);
        area_effect
    }

    pub fn cannon_bomb(&mut self, area: EntityRef, action: ActionRef, phase: i32) {
        let tree = self.tree(action.tree);
        let Action::CannonProjectileSpawn(spawn) = tree.get(action.id) else {
            panic!("a CannonProjectileSpawn action");
        };
        self.aoe(area).refuse_clones_spawn(&format!("drops {}", spawn.projectile));
        let a = self.aoe(area);
        let lifetime = if a.lifetime_override >= 0 {
            a.lifetime_override
        } else {
            a.data.life_duration_ms
        };
        let steps = lifetime / TICK_MS;
        let speed = if steps == 0 { 0 } else { spawn.height / steps };
        let data = thrown(self.records().projectile(&spawn.projectile));
        let side = self.aoe(area).side;
        let projectile = ProjectileEntity::new(self, &data, side);
        let projectile = self.push(Slot::Projectile(Box::new(projectile)));
        projectile_entity::drop_onto(self, projectile, area, spawn.height, speed);
        self.launch(projectile);
        let tick = self.tick();
        let (area_id, id) = (self.base_id(area), self.base_id(projectile));
        self.events.bomb_dropped(tick, area_id, &spawn.row.name, phase, id, lifetime);
    }

    pub fn ghost_area(
        &mut self,
        ghost: EntityRef,
        row: &str,
        x: i32,
        y: i32,
        target: Option<EntityRef>,
    ) -> EntityRef {
        if thrown(self.records().area_effect(row)).follows_parent {
            crate::refuse!(
                "{} makes {row}, which follows its parent, not modelled",
                self.we(ghost).name()
            );
        }
        let (side, level, name) = self.character_args(ghost);
        let area = self.create_area_effect_parented(
            row,
            x,
            y,
            side,
            level,
            None,
            "ghost_evo",
            &name,
            Some(ghost),
            None,
        );
        let tick = self.tick();
        let (ghost_id, area_id) = (self.base_id(ghost), self.base_id(area));
        let target_id = target.map(|t| self.base_id(t));
        self.events.ghost_area_made(tick, ghost_id, area_id, target_id);
        area
    }

    pub fn container_area_effect(
        &mut self,
        owner: EntityRef,
        action: &str,
        row: &str,
        x: i32,
        y: i32,
    ) -> EntityRef {
        if self.ch(owner).clone {
            crate::refuse!(
                "a clone's {action} drops {row}, whose clone byte nothing modelled reads"
            );
        }
        if thrown(self.records().area_effect(row)).follows_parent {
            crate::refuse!("{action} drops {row}, which follows its parent, not modelled");
        }
        let (side, level, name) = self.character_args(owner);
        self.create_area_effect_parented(
            row,
            x,
            y,
            side,
            level,
            None,
            "pop_balloon",
            &name,
            Some(owner),
            None,
        )
    }

    pub fn indicate(&mut self, unit: EntityRef, row: &str, target: EntityRef) -> EntityRef {
        let (ax, ay) = (self.we(target).view.x, self.we(target).view.y);
        let (side, level, name) = self.character_args(unit);
        let signal = self.create_area_effect_parented(
            row,
            ax,
            ay,
            side,
            level,
            None,
            "target_indicator",
            &name,
            Some(unit),
            None,
        );
        let unit_id = self.base_id(unit);
        self.holder.require_listed(signal, unit_id);
        signal
    }

    pub fn launch_at_signal(
        &mut self,
        unit: EntityRef,
        row: &str,
        signal: EntityRef,
        sx: i32,
        sy: i32,
        sz: i32,
    ) -> EntityRef {
        let data = thrown(self.records().projectile(row));
        let side = self.we(unit).side();
        let projectile = ProjectileEntity::new(self, &data, side);
        let projectile = self.push(Slot::Projectile(Box::new(projectile)));
        projectile_entity::launch_at_signal(self, projectile, unit, signal, sx, sy, sz);
        self.launch(projectile);
        projectile
    }

    /// The aims are optional; the SpawnHost/WorldEntity chain passes `&IntSupplier`.
    #[allow(clippy::too_many_arguments)]
    pub fn action_projectile_aimed(
        &mut self,
        owner: EntityRef,
        action: &str,
        row: &str,
        start_height: i32,
        aim_x: Option<&IntSupplier>,
        aim_y: Option<&IntSupplier>,
        spawn_class: bool,
        from_context: bool,
        target_id: Option<i32>,
        start_offset: i32,
        phase: i32,
        start: [Option<i32>; 2],
    ) {
        if self.as_ch(owner).is_some_and(|c| c.clone) {
            crate::refuse!("{action} launches {row} from a clone, which is not modelled");
        }
        // 17.456: such a building lives only for its own OnStartingAction (BarbLog1 dummies).
        let dummy = self.as_ch(owner).is_some_and(|c| c.entity.data.building && c.entity.data.deploy_time_ms == 0)
            && self.we(owner).view.state == crate::pathfinding::grid_entity_state::DEPLOYING;
        let starting = self.as_ch(owner).is_some_and(|c| c.entity.data.on_starting_action.as_deref() == Some(action));
        if dummy && !(starting && client_17_456::plays(self.records().tables().version())) {
            crate::refuse!(
                "{action} launches {row} from a building deploying without a DeployTime of its own, which is not modelled"
            );
        }
        let data = thrown(self.records().projectile(row));
        let libg = client_17_456::plays(self.records().tables().version());
        let at_current = !from_context && aim_x.is_none() && aim_y.is_none();
        if at_current
            && (self.as_ch(owner).is_none()
                || !libg
                    && character_entity::reference_held(self, owner)
                    && self.reads_launch_target(&data, character_entity::current_target(self, owner)))
        {
            crate::refuse!(
                "{action} launches {row} at the current target of {}, which is held or not a character's, not modelled",
                self.we(owner).name()
            );
        }
        let mut sx = start[0].unwrap_or(self.we(owner).view.x);
        let mut sy = start[1].unwrap_or(self.we(owner).view.y);
        let sz = start_height + if spawn_class { self.we(owner).view.z_total() } else { 0 };
        let hx = match aim_x {
            None => sx,
            Some(aim) => aim.get_as_int(self),
        };
        let hy = match aim_y {
            None => sy,
            Some(aim) => aim.get_as_int(self),
        } + area_effect_entity::spawn_aim_shift(self, self.we(owner).view.side, &data);
        let target = match target_id {
            Some(id) if from_context => {
                let live = self.live_object(id);
                // Asserts the object is a world entity.
                if let Some(t) = live {
                    self.we(t);
                }
                live
            }
            // 17.456: ActionSpawn_execute (0x11c1b74) reads the source's target only for a zero TargetFromContextName
            // key, and an unset name keys FNV-1a("") (0x162ec88), so a launch without one has no target.
            _ => None,
        };
        if start_offset != 0
            && let Some(target) = target
        {
            let mut toward = [self.we(target).view.x - sx, self.we(target).view.y - sy];
            fixed_math::normalize(&mut toward, start_offset);
            sx += toward[0];
            sy += toward[1];
        }
        let side = self.we(owner).side();
        let projectile = ProjectileEntity::new(self, &data, side);
        let projectile = self.push(Slot::Projectile(Box::new(projectile)));
        projectile_launcher::launch_from_action(self, projectile, owner, target, sx, sy, sz, hx, hy);
        self.launch(projectile);
        let tick = self.tick();
        let (owner_id, id) = (self.base_id(owner), self.base_id(projectile));
        self.events.action_projectile_launched(tick, owner_id, action, phase, id);
        if dummy {
            let hp = self.we_mut(owner).hit_points.as_mut().expect("a building's hit points");
            hp.hit_points = 0;
            hp.shield = 0;
        }
    }

    pub fn reads_launch_target(&self, data: &Arc<ProjectileData>, target: Option<EntityRef>) -> bool {
        data.homing
            || data.radius < 1
            || data.on_hit_target_action.is_some()
            || data.target_buff.is_some()
            || data.pushback > 0 && target.is_none_or(|t| self.we(t).has_movement_component())
            || data.chained_hit_radius > 0
    }

    /// `create_area_effect_parented` as an Option, for the impacts.rs caller.
    #[allow(clippy::too_many_arguments)]
    pub fn create_area_effect_nullable(
        &mut self,
        row: &str,
        x: i32,
        y: i32,
        side: i32,
        packed_level: i32,
        name: Option<&str>,
        how: &str,
        source: &str,
        parent: Option<EntityRef>,
        follow: Option<EntityRef>,
    ) -> Option<EntityRef> {
        Some(self.create_area_effect_parented(row, x, y, side, packed_level, name, how, source, parent, follow))
    }

    /// A character's side, packed level and name, as the creations here read them.
    fn character_args(&self, unit: EntityRef) -> (i32, i32, String) {
        let c = &self.ch(unit).entity;
        (c.side(), c.packed_level, c.name().to_owned())
    }
}
