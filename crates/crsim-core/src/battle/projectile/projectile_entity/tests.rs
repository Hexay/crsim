//! The row swap and the pending-damage hand-backs on a towers-only arena, a tower the target.

use std::sync::Arc;

use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::refusal::catch_refusal;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::tower_entity::tests::{KING, PRINCESS, tower_world};
use crate::pathfinding::grid_entities::EntityRef;

use super::*;

const ARROW: &str = "TowerPrincessProjectile";

fn row(w: &BattleWorld, name: &str) -> Arc<ProjectileData> {
    w.records.as_ref().expect("records").projectile(name).expect("projectile row")
}

fn projectile(w: &mut BattleWorld, data: &Arc<ProjectileData>, side: i32) -> EntityRef {
    let p = ProjectileEntity::new(w, data, side);
    w.push(Slot::Projectile(Box::new(p)))
}

/// Launched from the launcher's view at height 1000 to the target's.
fn launched(w: &mut BattleWorld, data: &Arc<ProjectileData>, from: EntityRef, to: EntityRef) -> EntityRef {
    let side = w.we(from).side();
    let p = projectile(w, data, side);
    let (fx, fy) = (w.we(from).view.x, w.we(from).view.y);
    let (tx, ty) = (w.we(to).view.x, w.we(to).view.y);
    launch(w, p, from, Some(to), fx, fy, 1000, tx, ty);
    p
}

#[test]
fn a_swap_keeps_the_battle_columns() {
    let Some((mut w, _, _)) = tower_world(PRINCESS, KING) else { return };
    let strong = row(&w, "AxeMan_EV1_Projectile_Strong1");
    let axe = projectile(&mut w, &strong, 0);

    change_projectile_data(&mut w, axe, "AxeMan_EV1_Projectile_Normal");
    assert_eq!(w.proj(axe).data.name, "AxeMan_EV1_Projectile_Normal");
    change_projectile_data(&mut w, axe, "AxeMan_EV1_Projectile_Strong2");
    assert_eq!(w.proj(axe).data.name, "AxeMan_EV1_Projectile_Strong2");
    let refused = catch_refusal(|| change_projectile_data(&mut w, axe, "AxeManProjectile"))
        .expect_err("a row whose columns differ");
    assert!(refused.to_string().contains("whose columns differ"), "{refused}");
}

#[test]
fn a_release_hands_the_damage_back_once() {
    let Some((mut w, tower, target)) = tower_world(PRINCESS, KING) else { return };
    let arrow = row(&w, ARROW);

    let released = launched(&mut w, &arrow, tower, target);
    on_registered(&mut w, released);
    let amount = tower_damage(&mut w, released);
    assert_eq!(w.we(target).view.pending_damage_amount, amount);
    release(&mut w, released);
    assert_eq!(w.we(target).view.pending_damage_amount, 0);
    assert!(!w.proj(released).pending_registered);
    release(&mut w, released);
    assert_eq!(w.we(target).view.pending_damage_amount, 0, "nothing left to hand back");

    let finished = launched(&mut w, &arrow, tower, target);
    on_registered(&mut w, finished);
    let amount = tower_damage(&mut w, finished);
    assert_eq!(w.we(target).view.pending_damage_amount, amount);
    finish_on_collision(&mut w, finished);
    assert_eq!(w.we(target).view.pending_damage_amount, 0);
    assert!(!w.proj(finished).pending_registered);
}

#[test]
fn a_projectile_that_is_not_homing_registers_nothing() {
    let Some((mut w, tower, target)) = tower_world(PRINCESS, KING) else { return };
    let straight = Arc::new(ProjectileData { homing: false, ..(*row(&w, ARROW)).clone() });

    let p = launched(&mut w, &straight, tower, target);
    on_registered(&mut w, p);
    assert_eq!(w.proj(p).target, Some(target), "it keeps its target");
    assert_eq!(w.we(target).view.pending_damage_amount, 0);
    assert!(!w.proj(p).pending_registered);
}

#[test]
fn a_shot_at_a_crown_tower_registers_its_crown_tower_damage() {
    let Some((mut w, tower, target)) = tower_world(PRINCESS, KING) else { return };
    let halved =
        Arc::new(ProjectileData { crown_tower_damage_percent: -50, ..(*row(&w, ARROW)).clone() });
    // This tower skips the world-entity construct step, which marks a king a crown-tower target.
    w.we_mut(target).target_view.crown_tower_target = true;

    let p = launched(&mut w, &halved, tower, target);
    on_registered(&mut w, p);
    assert_ne!(tower_damage(&mut w, p), damage(&mut w, p));
    let amount = tower_damage(&mut w, p);
    assert_eq!(w.we(target).view.pending_damage_amount, amount);
}

#[test]
fn a_removed_homing_target_pins_the_aim_where_it_stood() {
    let Some((mut w, tower, target)) = tower_world(PRINCESS, KING) else { return };
    let arrow = row(&w, ARROW);
    let p = launched(&mut w, &arrow, tower, target);
    let (tx, ty, tz) = (w.we(target).view.x, w.we(target).view.y, w.we(target).view.z);

    entity_removed(&mut w, p, target);
    entity_removed(&mut w, p, tower);

    let p = w.proj(p);
    assert_eq!((p.aim_x, p.aim_y, p.aim_z), (tx, ty, tz));
    assert_eq!((p.target, p.owner, p.root), (None, None, None));
}
