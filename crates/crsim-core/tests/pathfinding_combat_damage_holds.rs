//! The drains, the kill and the typed hit against the battle's holds.

mod pathfinding_combat_damage_fixture;

use crsim_core::pathfinding::combat::damage_application as da;
use crsim_core::pathfinding::combat::hit_points::HitPoints;
use pathfinding_combat_damage_fixture::{Q, hit_points};

fn tiebreaker() -> Q {
    Q {
        held: true,
        ..Q::default()
    }
}

fn ended() -> Q {
    Q {
        ended: true,
        ..Q::default()
    }
}

#[test]
fn drain_the_drain_passes_the_holds() {
    for mut holds in [tiebreaker(), ended()] {
        let mut hp = HitPoints::new(3052);
        assert!(!da::damage(&mut hp, 400, 0, 0, 0, &mut holds).landed);
        assert_eq!(hp.hit_points, 3052);
        let step = da::drain(&mut hp, 50, &mut holds);
        assert!(step.landed);
        assert_eq!(hp.hit_points, 3002);
    }
}

#[test]
fn drain_the_last_step_kills() {
    let mut last = HitPoints::new(3052);
    last.hit_points = 1;
    assert!(da::drain(&mut last, 1, &mut tiebreaker()).died);
    assert_eq!(last.hit_points, 0);

    let mut spared = HitPoints::new(3052);
    let mut untouchable = Q {
        untouchable: true,
        ..Q::default()
    };
    assert!(!da::drain(&mut spared, 50, &mut untouchable).landed);
    assert_eq!(spared.hit_points, 3052);
}

#[test]
fn drain_a_kamikaze_drain_is_refused_where_damage_is_forbidden() {
    for mut holds in [tiebreaker(), ended()] {
        let mut hp = HitPoints::new(532);
        assert!(da::kamikaze_drain(&mut hp, 53, &mut holds).landed);
        assert_eq!(hp.hit_points, 479);
    }
    let mut forbidden = HitPoints::new(532);
    let mut no_damage = Q {
        forbidden: true,
        ..Q::default()
    };
    assert!(!da::kamikaze_drain(&mut forbidden, 53, &mut no_damage).landed);
    assert_eq!(forbidden.hit_points, 532);
    // The tiebreaker's drain does not ask.
    assert!(da::drain(&mut forbidden, 53, &mut no_damage).landed);
}

#[test]
fn kill_worked_kills() {
    let held = || Q {
        held: true,
        ended: true,
        ..Q::default()
    };
    let mut dies = hit_points(452, 0);
    let result = da::kill(&mut dies, &mut held());
    assert!(result.died);
    assert_eq!(dies.hit_points, 0);

    let mut broken = hit_points(452, 300);
    assert!(!da::kill(&mut broken, &mut held()).died);
    assert_eq!([broken.hit_points, broken.shield], [452, 0]);

    let mut dented = hit_points(452, 900);
    assert!(!da::kill(&mut dented, &mut held()).died);
    assert_eq!([dented.hit_points, dented.shield], [452, 448]);
}

/// TypedHitTest's `Queries`: tick 7 unless set.
fn typed() -> Q {
    Q {
        tick: 7,
        ..Q::default()
    }
}

#[test]
fn typed_hit_lowers_the_hit_points() {
    let mut hp = hit_points(500, 0);
    let result = da::typed_hit(&mut hp, 120, 3, 0, 0, &mut typed());
    assert_eq!(hp.hit_points, 380);
    assert_eq!(result.applied, 120);
    assert!(!result.died);

    let mut dying = hit_points(100, 0);
    let death = da::typed_hit(&mut dying, 300, 4, 0, 0, &mut typed());
    assert_eq!(dying.hit_points, 0);
    assert_eq!(death.applied, 100);
    assert!(death.died);
}

#[test]
fn typed_hit_a_shield_takes_it() {
    let mut hp = hit_points(500, 200);
    let result = da::typed_hit(&mut hp, 120, 3, 0, 0, &mut typed());
    assert_eq!([hp.hit_points, hp.shield], [500, 80]);
    assert_eq!(result.applied, 120);
}

#[test]
fn typed_hit_the_holds_refuse() {
    let mut held = Q {
        held: true,
        ..typed()
    };
    let mut hp = hit_points(500, 0);
    assert_eq!(da::typed_hit(&mut hp, 120, 3, 0, 0, &mut held).applied, 0);
    assert_eq!(hp.hit_points, 500);

    let mut ended = Q {
        ended: true,
        ..typed()
    };
    assert_eq!(da::typed_hit(&mut hp, 120, 3, 0, 0, &mut ended).applied, 0);
    assert_eq!(hp.hit_points, 500);
}

#[test]
fn typed_hit_the_id_is_listed_once() {
    let mut hp = hit_points(500, 0);
    let mut q = typed();
    da::typed_hit(&mut hp, 100, 9, 0, 0, &mut q);
    assert!(hp.is_dedupe_listed(9));
    q.tick = 20;
    let again = da::typed_hit(&mut hp, 100, 9, 0, 0, &mut q);
    assert_eq!(again.applied, 0);
    assert_eq!(hp.hit_points, 400);
    assert_eq!(hp.dedupe_tick(9), 7, "the tick is left as it was");

    da::typed_hit(&mut hp, 50, 0, 0, 0, &mut q);
    da::typed_hit(&mut hp, 50, 0, 0, 0, &mut q);
    assert_eq!(hp.hit_points, 300, "id 0 is never refused");
}
