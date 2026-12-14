//! GameObjectFilterTest's slot exclusions, name comparison, character-only block, character lists
//! and list kinds.

use std::collections::BTreeSet;

use super::*;

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// One slot exclusion: its column, the question it asks, the answer that rejects, how it is set.
struct Exclusion {
    column: &'static str,
    question: &'static str,
    rejects_when: bool,
    set: fn(&mut GameObjectFilter),
    answer: fn(&mut Subject, bool),
}

const EXCLUSIONS: [Exclusion; 10] = [
    Exclusion { column: "FilterDead", question: "alive", rejects_when: false, set: |b| b.filter_dead = true, answer: |s, v| s.alive = v },
    Exclusion { column: "FilterBuildings", question: "building", rejects_when: true, set: |b| b.filter_buildings = true, answer: |s, v| s.building = v },
    Exclusion { column: "FilterHidden", question: "hidden", rejects_when: true, set: |b| b.filter_hidden = true, answer: |s, v| s.hidden = v },
    Exclusion { column: "FilterUnderground", question: "underground", rejects_when: true, set: |b| b.filter_underground = true, answer: |s, v| s.underground = v },
    Exclusion { column: "FilterTowers", question: "crownTower", rejects_when: true, set: |b| b.filter_towers = true, answer: |s, v| s.crown_tower = v },
    Exclusion { column: "FilterSummoner", question: "summoner", rejects_when: true, set: |b| b.filter_summoner = true, answer: |s, v| s.summoner = v },
    Exclusion { column: "FilterFlying", question: "flying", rejects_when: true, set: |b| b.filter_flying = true, answer: |s, v| s.flying = v },
    Exclusion { column: "FilterIfNoHitpointComponent", question: "hasHitPoints", rejects_when: false, set: |b| b.filter_if_no_hitpoint_component = true, answer: |s, v| s.has_hit_points = v },
    Exclusion { column: "FilterPrincessTowers", question: "princessTower", rejects_when: true, set: |b| b.filter_princess_towers = true, answer: |s, v| s.princess_tower = v },
    Exclusion { column: "FilterClones", question: "clone", rejects_when: true, set: |b| b.filter_clones = true, answer: |s, v| s.clone = v },
];

#[test]
fn exclusions() {
    let undead = || GameObjectFilter { filter_dead: false, ..own() };
    for e in &EXCLUSIONS {
        let mut on = undead();
        (e.set)(&mut on);
        let mut got = Vec::new();
        for answer in [false, true] {
            let s = subject(|s| (e.answer)(s, answer));
            got.push(matches(&on, &s));
            assert!(s.asked().contains(&e.question), "{} asks", e.column);
        }
        let expected = if e.rejects_when { [1, 0] } else { [0, 1] };
        assert_eq!(got, expected, "{}", e.column);

        let clear = subject(|s| (e.answer)(s, e.rejects_when));
        assert_eq!(matches(&undead(), &clear), 1, "{} clear accepts", e.column);
        assert!(!clear.asked().contains(&e.question), "{} clear asks nothing", e.column);
    }

    let mut every = own();
    for e in &EXCLUSIONS {
        (e.set)(&mut every);
    }
    let fails_all = subject(|s| EXCLUSIONS.iter().for_each(|e| (e.answer)(s, e.rejects_when)));
    assert_eq!(matches(&every, &fails_all), 0);
    assert_eq!(fails_all.asked(), ["alive"], "only the first is asked");

    let passes_all = subject(|s| EXCLUSIONS.iter().for_each(|e| (e.answer)(s, !e.rejects_when)));
    assert_eq!(matches(&every, &passes_all), 1);
    let order: Vec<&str> = EXCLUSIONS.iter().map(|e| e.question).collect();
    assert_eq!(passes_all.asked(), order, "in this order");
}

#[test]
fn filter_dead_default() {
    assert!(GameObjectFilter::default().filter_dead);
    assert_eq!(matches(&own(), &subject(|s| s.alive = false)), 0);
}

#[test]
fn same_objects() {
    let on = GameObjectFilter { filter_same_objects: true, ..own() };
    let got = [
        matches_named(&on, &plain(), 0, "Knight"),
        matches_named(&on, &plain(), 0, "Archer"),
        matches_named(&own(), &plain(), 0, "Knight"),
        matches_named(&on, &plain(), 0, "Knight_EV1"),
    ];
    assert_eq!(got, [0, 1, 1, 1]);
}

#[test]
fn character_only() {
    let attached = GameObjectFilter { match_attached_children: true, ..own() };
    let got = [
        matches(&own(), &plain()),
        matches(&own(), &subject(|s| s.attached_child = true)),
        matches(&attached, &subject(|s| s.attached_child = true)),
    ];
    assert_eq!(got, [1, 0, 1]);

    let states = [0, 3, 5, 8, 12, 13, 14];
    let state_columns: [(&str, GameObjectFilter, &[i32]); 3] = [
        ("FilterJumping", GameObjectFilter { filter_jumping: true, ..own() }, &[5]),
        ("FilterDragging", GameObjectFilter { filter_dragging: true, ..own() }, &[12, 13]),
        ("FilterCloning", GameObjectFilter { filter_cloning: true, ..own() }, &[8]),
    ];
    for (column, filter, rejected) in &state_columns {
        for state in states {
            let expected = if rejected.contains(&state) { 0 } else { 1 };
            assert_eq!(matches(filter, &subject(|s| s.state = state)), expected, "{column} state {state}");
        }
    }

    let dash = GameObjectFilter { filter_dash_immune: true, ..own() };
    let got = [
        matches(&dash, &subject(|s| {
            s.state = 3;
            s.dash_immune_ms = 1;
        })),
        matches(&dash, &subject(|s| s.state = 3)),
        matches(&dash, &subject(|s| {
            s.state = 5;
            s.dash_immune_ms = 1;
        })),
    ];
    assert_eq!(got, [0, 1, 1]);

    let blind = GameObjectFilter { respect_dodging_damage_cooldown: false, ..dash.clone() };
    let mut left = Vec::new();
    for f in [&dash, &blind, &own()] {
        for state in [1, 5] {
            left.push(matches(f, &subject(|s| {
                s.state = state;
                s.dash_immune_ms = 150;
                s.dash_immunity_left_ms = 50;
            })));
        }
    }
    assert_eq!(left, [0, 0, 1, 1, 1, 1]);
    assert!(dash.respect_dodging_damage_cooldown);

    let invisible = GameObjectFilter { filter_invisible: true, ..own() };
    let got: Vec<i32> = [0, 1, 5, -1].iter().map(|&n| matches(&invisible, &subject(|s| s.invisible = n))).collect();
    assert_eq!(got, [1, 0, 0, 1]);

    let pushback = GameObjectFilter { filter_pushback_ignore: true, ..own() };
    let got = [matches(&pushback, &plain()), matches(&pushback, &subject(|s| s.ignores_pushback = true))];
    assert_eq!(got, [1, 0]);

    let projectiles = GameObjectFilter {
        match_team_own: true,
        match_type_projectiles: true,
        filter_jumping: true,
        filter_invisible: true,
        filter_pushback_ignore: true,
        ..GameObjectFilter::default()
    };
    let shot = subject(|s| {
        s.kind = subject::PROJECTILE;
        s.state = 5;
        s.attached_child = true;
        s.invisible = 1;
        s.ignores_pushback = true;
    });
    assert_eq!(matches(&projectiles, &shot), 1, "the character-only block is skipped for other kinds");
}

#[test]
fn character_lists() {
    let include = |items: &[&str]| GameObjectFilter { include_characters_with_data: names(items), ..own() };
    let exclude = |items: &[&str]| GameObjectFilter { exclude_characters_with_data: names(items), ..own() };
    let got = [
        matches(&include(&["Knight"]), &plain()),
        matches(&include(&["Archer", "Knight"]), &plain()),
        matches(&include(&["Archer"]), &plain()),
    ];
    assert_eq!(got, [1, 1, 0]);
    let got = [
        matches(&exclude(&["Knight"]), &plain()),
        matches(&exclude(&["Archer", "Knight"]), &plain()),
        matches(&exclude(&["Archer"]), &plain()),
    ];
    assert_eq!(got, [0, 0, 1]);
    let both = GameObjectFilter { exclude_characters_with_data: names(&["Knight"]), ..include(&["Knight"]) };
    assert_eq!(matches(&both, &plain()), 0);
    let projectiles = GameObjectFilter {
        match_team_own: true,
        match_type_projectiles: true,
        include_characters_with_data: names(&["Archer"]),
        ..GameObjectFilter::default()
    };
    assert_eq!(matches(&projectiles, &subject(|s| s.kind = subject::PROJECTILE)), 1);
}

#[test]
fn list_only_kinds() {
    let kamikaze = GameObjectFilter { filter_kamikaze: true, ..own() };
    let resurrect = GameObjectFilter { filter_ignore_resurrect: true, ..own() };
    let spirit = subject(|s| s.kamikaze = true);
    let golem = subject(|s| s.ignores_resurrect = true);
    let got = [matches(&kamikaze, &plain()), matches(&kamikaze, &spirit), matches(&kamikaze, &golem)];
    assert_eq!(got, [1, 0, 1]);
    let got = [matches(&resurrect, &plain()), matches(&resurrect, &spirit), matches(&resurrect, &golem)];
    assert_eq!(got, [1, 1, 0]);

    let shot = subject(|s| {
        s.kind = subject::PROJECTILE;
        s.kamikaze = true;
        s.ignores_resurrect = true;
    });
    let both = GameObjectFilter {
        match_type_projectiles: true,
        filter_kamikaze: true,
        filter_ignore_resurrect: true,
        ..own()
    };
    assert_eq!(matches(&both, &shot), 1, "a projectile is not asked");
    assert!(!shot.asked().iter().any(|q| *q == "kamikaze" || *q == "ignoresResurrect"));

    let self_filter = GameObjectFilter { filter_self: true, ..own() };
    let s = plain();
    assert!(!self_filter.matches_by_asker(&s, 0, "Other", true).unwrap(), "the asker");
    assert!(self_filter.matches_by_asker(&s, 0, "Other", false).unwrap(), "another object");
    assert!(self_filter.matches_by_asker_id(&s, 0, "Other", false, 7), "another object, by id");
    let refused = self_filter.matches(&s, 0, "Other").expect_err("refused without its asker");
    assert_eq!(
        refused.message(),
        "a game object filter that lists the kind Self is asked without its asker, which is not modelled"
    );
}
