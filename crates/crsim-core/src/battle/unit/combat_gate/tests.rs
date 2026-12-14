//! What the combat gate does to an entity casting its ability, and to one that stops acting.
//! Crown towers stand in for bare views: the gate reads only the view and the targeting.

use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::tower_entity::tests::{tower_world, KING, PRINCESS};
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;

use super::targeting_on;

fn casting(w: &mut BattleWorld, caster: EntityRef, target: EntityRef) {
    let entity = w.we_mut(caster);
    entity.view.state = states::CASTING;
    entity.view.deploy_countdown = 0;
    entity.targeting.reference = Some(target);
}

#[test]
fn a_cast_keeping_its_target_switches_off() {
    let Some((mut w, caster, target)) = tower_world(PRINCESS, KING) else { return };
    casting(&mut w, caster, target);

    let on = targeting_on(&mut w, caster, true, true, 50, true, true, &mut |_| {});

    assert!(!on);
    assert_eq!(w.we(caster).targeting.reference, Some(target));
}

#[test]
fn a_cast_not_keeping_its_target_acts() {
    let Some((mut w, caster, target)) = tower_world(PRINCESS, KING) else { return };
    casting(&mut w, caster, target);

    let on = targeting_on(&mut w, caster, true, true, 50, true, false, &mut |_| {});

    assert!(on);
}

#[test]
fn a_dead_tower_drops_its_reference_and_keeps_its_switch_off() {
    let Some((mut w, tower, target)) = tower_world(PRINCESS, KING) else { return };
    w.we_mut(tower).targeting.reference = Some(target);

    let on = targeting_on(&mut w, tower, true, false, 50, true, false, &mut |_| {});

    assert!(!on);
    assert_eq!(w.we(tower).targeting.reference, None);
    assert_eq!(w.we(tower).targeting.previous_reference, Some(target));
}

#[test]
fn a_stun_drops_the_reference_even_while_switched_off() {
    let Some((mut w, tower, target)) = tower_world(PRINCESS, KING) else { return };
    w.we_mut(tower).targeting.reference = Some(target);

    let on = targeting_on(&mut w, tower, false, true, 0, true, false, &mut |_| {});

    assert!(!on);
    assert_eq!(w.we(tower).targeting.reference, None);
}
