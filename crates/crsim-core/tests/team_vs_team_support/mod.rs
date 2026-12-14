//! Shared setup for the 2v2 (TvT) match tests: real matches under the shipped tables, and a
//! hand-built LadderWorld standing in for the 2v2 arena (123411's tower layout).
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, OnceLock};

use crsim_core::battle::battle_random::BattleRandom;
use crsim_core::battle::data::battle_records::BattleRecords;
use crsim_core::battle::data::failure::Built;
use crsim_core::battle::r#match::hand::Hand;
use crsim_core::battle::r#match::ladder_match::{ClearedKind, LadderMatch, LadderWorld};
use crsim_core::battle::refusal::Refusal;
use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_tables::battle::data::game_tables::GameTables;
#[allow(unused_imports)]
pub use common::no_tables;

const DECK: [&str; 8] = ["Knight", "Archer", "Giant", "MiniPekka", "Valkyrie", "Musketeer", "Bomber", "Fireball"];
const ARENA_LENGTH: i32 = 32000;

fn records() -> BattleRecords {
    static TABLES: OnceLock<Arc<GameTables>> = OnceLock::new();
    let tables =
        TABLES.get_or_init(|| Arc::new(GameTables::load(&common::tables_dir()).expect("tables load")));
    BattleRecords::new(tables.clone())
}

pub fn ladder(players: usize, game_mode: &str) -> Built<LadderMatch> {
    let decks: Vec<Vec<String>> = (0..players).map(|_| DECK.iter().map(|c| c.to_string()).collect()).collect();
    LadderMatch::in_mode(
        &mut BattleRandom::new(7),
        &records(),
        ARENA_LENGTH,
        &decks,
        &vec![0; players],
        &vec![vec![0; 8]; players],
        &vec![Vec::new(); players],
        game_mode,
    )
}

#[derive(Clone)]
pub struct Ent {
    pub id: i32,
    name: &'static str,
    side: i32,
    king: bool,
    princess: bool,
    tower: bool,
    pub hp: Option<i32>,
    x: i32,
    y: i32,
    pub listed: bool,
}

pub struct World {
    pub ladder: LadderMatch,
    records: BattleRecords,
    pub ents: Vec<Ent>,
    pub circled: Vec<i32>,
}

fn tower(id: i32, name: &'static str, side: i32, x: i32, hp: Option<i32>) -> Ent {
    let (king, princess) = (name == "KingTower", name == "PrincessTower");
    let y = match (side & 1 == 0, princess) {
        (true, false) => 3000,
        (true, true) => 6500,
        (false, false) => 29000,
        (false, true) => 25500,
    };
    Ent { id, name, side, king, princess, tower: true, hp, x, y, listed: true }
}

pub fn troop(id: i32, side: i32, x: i32, y: i32) -> Ent {
    Ent { id, name: "Knight", side, king: false, princess: false, tower: false, hp: Some(100), x, y, listed: true }
}

impl World {
    /// 20261128-123411's tower layout: K,P per side 0..3, then one KingTowerMiddle per team.
    pub fn teams() -> World {
        let mut ents = Vec::new();
        for side in 0..4 {
            let (kx, px) = if side < 2 { (11000, 14500) } else { (7000, 3500) };
            ents.push(tower(5000000 + 2 * side, "KingTower", side, kx, Some(5789)));
            ents.push(tower(5000001 + 2 * side, "PrincessTower", side, px, Some(3052)));
        }
        ents.push(tower(5000008, "KingTowerMiddle", 0, 9000, None));
        ents.push(tower(5000009, "KingTowerMiddle", 1, 9000, None));
        World { ladder: ladder(4, "TeamVsTeam").expect("TvT match"), records: records(), ents, circled: Vec::new() }
    }

    pub fn one_v_one() -> World {
        let mut ents = Vec::new();
        for side in 0..2 {
            ents.push(tower(5000000 + 3 * side, "KingTower", side, 9000, Some(4824)));
            ents.push(tower(5000001 + 3 * side, "PrincessTower", side, 3500, Some(3052)));
            ents.push(tower(5000002 + 3 * side, "PrincessTower", side, 14500, Some(3052)));
        }
        World { ladder: ladder(2, "Ladder").expect("1v1 match"), records: records(), ents, circled: Vec::new() }
    }

    pub fn find(&mut self, id: i32) -> &mut Ent {
        self.ents.iter_mut().find(|e| e.id == id).expect("entity")
    }

    fn at(&self, entity: EntityRef) -> &Ent {
        &self.ents[entity.0 as usize]
    }

    /// The deck index in a side's first hand slot.
    pub fn hand_card(&self, side: i32) -> i32 {
        let slots = self.ladder.side(side).hand.slots();
        assert_ne!(slots[0], Hand::EMPTY);
        slots[0]
    }
}

impl LadderWorld for World {
    fn ladder(&self) -> &LadderMatch {
        &self.ladder
    }
    fn ladder_mut(&mut self) -> &mut LadderMatch {
        &mut self.ladder
    }
    fn records(&self) -> &BattleRecords {
        &self.records
    }
    fn live(&self) -> Vec<EntityRef> {
        (0..self.ents.len()).filter(|&i| self.ents[i].listed).map(|i| EntityRef(i as u32)).collect()
    }
    fn entity_id(&self, entity: EntityRef) -> i32 {
        self.at(entity).id
    }
    fn is_listed(&self, entity: EntityRef) -> bool {
        self.at(entity).listed
    }
    fn cleared_kind(&self, entity: EntityRef) -> ClearedKind {
        if self.at(entity).tower { ClearedKind::Tower } else { ClearedKind::Character }
    }
    fn is_world_entity(&self, _: EntityRef) -> bool {
        true
    }
    fn tower_rows(&self, entity: EntityRef) -> Option<(bool, bool)> {
        let e = self.at(entity);
        e.tower.then_some((e.king, e.princess))
    }
    fn side(&self, entity: EntityRef) -> i32 {
        self.at(entity).side
    }
    fn name(&self, entity: EntityRef) -> String {
        self.at(entity).name.to_owned()
    }
    fn position(&self, entity: EntityRef) -> (i32, i32) {
        (self.at(entity).x, self.at(entity).y)
    }
    fn hit_points(&self, entity: EntityRef) -> Option<i32> {
        self.at(entity).hp
    }
    fn clearing_removal(&mut self, _: EntityRef) {
        unreachable!("no tiebreaker runs here")
    }
    fn clearing_kill(&mut self, _: EntityRef) -> Built<()> {
        unreachable!("no tiebreaker runs here")
    }
    fn circle_kill(&mut self, entity: EntityRef, _: i32) {
        let e = &mut self.ents[entity.0 as usize];
        e.hp = Some(0);
        self.circled.push(e.id);
    }
    fn drain(&mut self, _: EntityRef, _: i32) {
        unreachable!("no tiebreaker runs here")
    }
    fn set_hits_held(&mut self, _: bool) {}
    fn set_match_ended(&mut self, _: bool) {}
    fn tiebreak_step_end(&mut self) {}
    fn holder_cleanup(&mut self) {}
    fn draw(&mut self, _range: i32, _caller: &'static str) -> i32 {
        unreachable!("a TvT match settles no best-of tie")
    }
}

/// The refusal `f` panics with, or None when it returns.
pub fn refusal<T>(f: impl FnOnce() -> T) -> Option<String> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(_) => None,
        Err(payload) => Some(payload.downcast_ref::<Refusal>().expect("a refusal, not another panic").message().to_owned()),
    }
}
