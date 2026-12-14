//! The filter test as its recorded cases pin it: the test subject, the team and type gates and the
//! tag exclusion. Split: tests/kinds.rs holds the slot exclusions and the character-only cases.

mod kinds;

use std::cell::RefCell;

use super::GameObjectFilter;
use crate::battle::filter::filter_subject::{self as subject, FilterSubject};

/// A subject whose every answer a case sets, which records the questions it was asked.
#[derive(Clone)]
struct Subject {
    kind: i32,
    side: i32,
    tags: i64,
    crown_tower: bool,
    building: bool,
    alive: bool,
    hidden: bool,
    underground: bool,
    summoner: bool,
    flying: bool,
    has_hit_points: bool,
    princess_tower: bool,
    clone: bool,
    attached_child: bool,
    name: String,
    state: i32,
    dash_immune_ms: i32,
    dash_immunity_left_ms: i32,
    invisible: i32,
    ignores_pushback: bool,
    kamikaze: bool,
    ignores_resurrect: bool,
    asked: RefCell<Vec<&'static str>>,
}

impl Default for Subject {
    fn default() -> Self {
        Subject {
            kind: subject::CHARACTER,
            side: 0,
            tags: 0,
            crown_tower: false,
            building: false,
            alive: true,
            hidden: false,
            underground: false,
            summoner: false,
            flying: false,
            has_hit_points: true,
            princess_tower: false,
            clone: false,
            attached_child: false,
            name: "Knight".to_owned(),
            state: 0,
            dash_immune_ms: 0,
            dash_immunity_left_ms: 0,
            invisible: 0,
            ignores_pushback: false,
            kamikaze: false,
            ignores_resurrect: false,
            asked: RefCell::new(Vec::new()),
        }
    }
}

impl Subject {
    fn ask(&self, question: &'static str, answer: bool) -> bool {
        self.asked.borrow_mut().push(question);
        answer
    }

    fn asked(&self) -> Vec<&'static str> {
        self.asked.borrow().clone()
    }
}

impl FilterSubject for Subject {
    fn object_type(&self) -> i32 {
        self.kind
    }
    fn team(&self) -> i32 {
        self.side & 1
    }
    fn tags(&self) -> i64 {
        self.tags
    }
    fn crown_tower(&self) -> bool {
        self.ask("crownTower", self.crown_tower)
    }
    fn building(&self) -> bool {
        self.ask("building", self.building)
    }
    fn alive(&self) -> bool {
        self.ask("alive", self.alive)
    }
    fn hidden(&self) -> bool {
        self.ask("hidden", self.hidden)
    }
    fn underground(&self) -> bool {
        self.ask("underground", self.underground)
    }
    fn summoner(&self) -> bool {
        self.ask("summoner", self.summoner)
    }
    fn flying(&self) -> bool {
        self.ask("flying", self.flying)
    }
    fn has_hit_points(&self) -> bool {
        self.ask("hasHitPoints", self.has_hit_points)
    }
    fn princess_tower(&self) -> bool {
        self.ask("princessTower", self.princess_tower)
    }
    fn is_clone(&self) -> bool {
        self.ask("clone", self.clone)
    }
    fn attached_child(&self) -> bool {
        self.attached_child
    }
    fn row_name(&self) -> &str {
        &self.name
    }
    fn state(&self) -> i32 {
        self.state
    }
    fn dash_immune_ms(&self) -> i32 {
        self.dash_immune_ms
    }
    fn dash_immunity_left_ms(&self) -> i32 {
        self.dash_immunity_left_ms
    }
    fn invisible_counter(&self) -> i32 {
        self.invisible
    }
    fn ignores_pushback(&self) -> bool {
        self.ignores_pushback
    }
    fn kamikaze(&self) -> bool {
        self.ask("kamikaze", self.kamikaze)
    }
    fn ignores_resurrect(&self) -> bool {
        self.ask("ignoresResurrect", self.ignores_resurrect)
    }
}

fn subject(setup: impl FnOnce(&mut Subject)) -> Subject {
    let mut s = Subject::default();
    setup(&mut s);
    s
}

fn plain() -> Subject {
    Subject::default()
}

fn own() -> GameObjectFilter {
    GameObjectFilter { match_team_own: true, match_type_characters: true, ..GameObjectFilter::default() }
}

fn matches(filter: &GameObjectFilter, s: &Subject) -> i32 {
    matches_named(filter, s, 0, "Other")
}

fn matches_named(filter: &GameObjectFilter, s: &Subject, team: i32, name: &str) -> i32 {
    s.asked.borrow_mut().clear();
    i32::from(filter.matches(s, team, name).expect("no asker is needed"))
}

#[test]
fn team_gate() {
    let mut got = Vec::new();
    for own_column in [true, false] {
        for side in [0, 1] {
            let f = GameObjectFilter {
                match_team_own: own_column,
                match_team_enemy: !own_column,
                match_type_characters: true,
                ..GameObjectFilter::default()
            };
            got.push(matches(&f, &subject(|s| s.side = side)));
        }
    }
    assert_eq!(got, [1, 0, 0, 1]);
    assert_eq!(matches(&own(), &subject(|s| s.side = 2)), 1, "side 2 is own against team 0");
    for side in [0, 1] {
        let f = GameObjectFilter { match_type_characters: true, ..GameObjectFilter::default() };
        assert_eq!(matches(&f, &subject(|s| s.side = side)), 0, "neither team column accepts nothing");
    }
}

#[test]
fn type_gate() {
    let both = GameObjectFilter {
        match_team_own: true,
        match_team_enemy: true,
        match_type_characters: true,
        ..GameObjectFilter::default()
    };
    for kind in [subject::PROJECTILE, subject::AREA_EFFECT, subject::GOBLIN_REF] {
        let mut with = both.clone();
        if kind == subject::PROJECTILE {
            with.match_type_projectiles = true;
        } else if kind == subject::AREA_EFFECT {
            with.match_type_aoe = true;
        } else {
            with.match_type_goblin_ref = true;
        }
        assert_eq!(matches(&with, &subject(|s| s.kind = kind)), 1, "type {kind} with its column");
        assert_eq!(matches(&both, &subject(|s| s.kind = kind)), 0, "type {kind} without");
    }
    let everything = GameObjectFilter {
        match_type_projectiles: true,
        match_type_aoe: true,
        match_type_goblin_ref: true,
        match_towers: true,
        match_type_buildings: true,
        ..both.clone()
    };
    for kind in [0, 1, 2, 7, 8] {
        assert_eq!(matches(&everything, &subject(|s| s.kind = kind)), 0, "type {kind} is never accepted");
    }
    let towers = GameObjectFilter { match_team_own: true, match_towers: true, ..GameObjectFilter::default() };
    let buildings =
        GameObjectFilter { match_team_own: true, match_type_buildings: true, ..GameObjectFilter::default() };
    let neither = GameObjectFilter { match_team_own: true, match_team_enemy: true, ..GameObjectFilter::default() };
    let got = [
        matches(&both, &plain()),
        matches(&neither, &plain()),
        matches(&towers, &subject(|s| s.crown_tower = true)),
        matches(&towers, &plain()),
        matches(&buildings, &subject(|s| s.building = true)),
        matches(&buildings, &plain()),
    ];
    assert_eq!(got, [1, 0, 1, 0, 1, 0]);
}

#[test]
fn filter_tags() {
    let f = GameObjectFilter { filter_tags: 0b0101, ..own() };
    let got: Vec<i32> =
        [0, 0b0001, 0b0100, 0b0101, 0b1010].iter().map(|&tags| matches(&f, &subject(|s| s.tags = tags))).collect();
    assert_eq!(got, [1, 0, 0, 0, 1]);
    assert_eq!(matches(&own(), &subject(|s| s.tags = -1)), 1);
}

