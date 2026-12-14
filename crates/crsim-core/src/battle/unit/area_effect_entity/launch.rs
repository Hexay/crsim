//! An area effect's ActionSpawn of a projectile (17.456 MegaDraft's rolling-log dummies).
//! 16.635 area effects have no launch; the native shape is settled by 20261203-072446.

use crate::battle::action::functions::IntSupplier;
use crate::battle::data::client_17_456;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity::{self, ProjectileEntity};
use crate::battle::unit::area_effect_entity::y_direction;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;

/// 17.456's ActionSpawn_spawnProjectiles (0x11c262c) moves every aim MinDistance toward the enemy.
pub fn spawn_aim_shift(w: &BattleWorld, side: i32, data: &ProjectileData) -> i32 {
    if client_17_456::plays(w.records().tables().version()) { y_direction(side) * data.min_distance } else { 0 }
}

/// Launches from the area effect's point at its side and level, aimed at the row's target
/// expressions, or without them at the point itself.
#[allow(clippy::too_many_arguments)]
pub fn spawn_projectile(
    w: &mut BattleWorld,
    me: EntityRef,
    action: &str,
    row: &str,
    start_height: i32,
    aim_x: Option<&IntSupplier>,
    aim_y: Option<&IntSupplier>,
    from_context: bool,
    start_offset: i32,
    phase: i32,
    start: [Option<i32>; 2],
) {
    let data = thrown(w.records().projectile(row));
    let unaimed = aim_x.is_none() && aim_y.is_none();
    if from_context
        || start_offset != 0
        || aim_x.is_none() != aim_y.is_none()
        || unaimed && data.min_distance == 0
    {
        crate::refuse!("{action} launches {row} from an area effect without a target point, which is not modelled");
    }
    if !data.unmodelled_columns.is_empty()
        || data.pingpong_visual_time_ms >= 1
        || data.drag_back_speed >= 1
        || data.random_delay_ms >= 1
    {
        crate::refuse!("{action} launches {row} from an area effect, whose flight is not modelled");
    }
    let (sx, sy, side, level) = {
        let a = w.aoe(me);
        (start[0].unwrap_or(a.x), start[1].unwrap_or(a.y), a.side, a.packed_level)
    };
    let hx = aim_x.map_or(sx, |a| a.get_as_int(w));
    let hy = aim_y.map_or(sy, |a| a.get_as_int(w)) + spawn_aim_shift(w, side, &data);
    let projectile = ProjectileEntity::new(w, &data, side);
    let projectile = w.push(Slot::Projectile(Box::new(projectile)));
    // The area effect is no WorldEntity, so the projectile flies ownerless like a projectile's spawn.
    projectile_entity::place(w, projectile, None, None, None, level, sx, sy, start_height, hx, hy, sx, sy);
    // ActionSpawn_spawnProjectiles 0x11c262c launches with the area effect as source.
    w.proj_mut(projectile).area_launcher = Some(me);
    w.launch(projectile);
    let tick = w.tick();
    let (owner_id, id) = (w.base_id(me), w.base_id(projectile));
    w.events.action_projectile_launched(tick, owner_id, action, phase, id);
}
