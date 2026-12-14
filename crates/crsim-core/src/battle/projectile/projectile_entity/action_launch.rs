//! A projectile's ActionSpawnToLocation of a projectile (17.456 Fireball1 meteor): libg
//! ActionSpawn_spawnProjectiles (0x11c262c) starts it at the row's position expressions and aims it
//! at the target expressions, defaulting to the start.

use super::{ProjectileEntity, place, refuse_unit_only};
use crate::battle::action::functions::IntSupplier;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;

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
    let [Some(sx), Some(sy)] = start else {
        crate::refuse!("{action} launches {row} from a projectile without a start point, which is not modelled");
    };
    if from_context || start_offset != 0 || !data.unmodelled_columns.is_empty() || data.drag_back_speed >= 1 {
        crate::refuse!("{action} launches {row} from a projectile, whose flight is not modelled");
    }
    let (side, root, level, deploy, cast_id) = {
        let p = w.proj(me);
        (p.side, p.root, p.packed_level, p.deploy_index, p.cast_id)
    };
    let hx = aim_x.map_or(sx, |a| a.get_as_int(w));
    let hy = aim_y.map_or(sy, |a| a.get_as_int(w));
    let projectile = ProjectileEntity::new(w, &data, side);
    let projectile = w.push(Slot::Projectile(Box::new(projectile)));
    refuse_unit_only(w, projectile, "launched by a projectile's action");
    place(w, projectile, None, root, None, level, sx, sy, start_height, hx, hy, sx, sy);
    let p = w.proj_mut(projectile);
    p.delay_ms = 0;
    p.deploy_index = deploy;
    p.cast_id = cast_id;
    // ActionSpawn_execute 0x11c1b74 hands the context source to the request as the owner (+0x128): a damage
    // reaction's creator while the launcher is in the battle (craft VK4).
    p.impact_parent = Some(me);
    // 17.456: the launching projectile's buff copies copy on again (0x12da1d0), e.g. GoblinMachine minis.
    if crate::battle::data::client_17_456::plays(w.records().tables().version()) {
        w.launch_spawned_by(projectile, me);
    } else {
        w.launch(projectile);
    }
    let tick = w.tick();
    let (owner_id, id) = (w.base_id(me), w.base_id(projectile));
    w.events.action_projectile_launched(tick, owner_id, action, phase, id);
}
