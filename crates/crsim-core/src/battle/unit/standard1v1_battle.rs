//! The standard 1v1 battle: towers from the sides' spawn groups, card plays as commands, a Ladder match.
//! This file: constructors, towers, spawn objects and addPlayerData.
//! Split: standard1v1_battle/commands.rs holds records, commands and bookkeeping,
//! plays.rs the card play (queue, withdraw, runPlay), ladder.rs the ladder match,
//! abilities.rs, mirror.rs, variant.rs, placement.rs (place, masks, previews, tunnel),
//! spawns.rs, host.rs the battle host a step runs against; teams.rs the 2v2 (TvT) arena,
//! native-derived.

mod abilities;
mod augment;
mod best_of;
mod commands;
mod host;
mod ladder;
mod mirror;
mod placement;
mod plays;
mod spawns;
mod summoner;
mod teams;
mod touchdown;
mod variant;

pub use touchdown::is_touchdown;

pub use commands::{
    AbilityUse, Command, CommandKind, GivenItem, LANE_BASED_DEPLOY_SEQUENCE, PLAY_DELAY_TICKS, PROMISE_TICKS, Play,
    PlayBook, SYMMETRICAL_DEPLOY_SNAP, StandardCommand,
};

use std::sync::Arc;

use crsim_tables::battle::data::game_row::GameRow;
use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::battle::Battle;
use crate::battle::battle_mode::BattleMode;
use crate::battle::data::failure::{Built, Failure, check_argument};
use crate::battle::entity_holder;
use crate::battle::r#match::ladder_match::{GAME_MODE, LadderMatch, TEAM_PLAYERS};
use crate::pathfinding::grid::tile_map::{CELL_UNITS, TileMap};
use crate::pathfinding::grid_entities::EntityRef;

use super::battle_world::BattleWorld;
use super::tower_entity;
use super::world_entity::{SIDE_BOTTOM, SIDE_TOP};

pub const DEFAULT_LEVEL: i32 = 11;
pub const PRINCESS_TOWERS: &str = "King_PrincessTowers";
const SPAWN_GROUPS: &str = "spawn_groups";
const SPAWN_GROUP_OBJECTS: &str = "Objects";
const SPAWN_GROUP_MIRROR_Y: &str = "MirrorY";
const SPAWN_OBJECT_FIELDS: [&str; 3] = ["Data", "x", "y"];
pub const NO_PICK: i32 = -1;

/// `Standard1v1Battle.Towers`: one side's tower selection (spawn group) and levels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Towers {
    pub spawn_group: String,
    pub king_level: i32,
    pub level: i32,
}

struct SpawnObject {
    data: String,
    x: i32,
    y: i32,
}

#[derive(Clone)]
pub struct Standard1v1Battle {
    pub world: BattleWorld,
    pub battle: Battle<StandardCommand>,
    pub towers: Vec<Towers>,
    pub book: PlayBook,
}

impl Standard1v1Battle {
    pub fn new(tables: &Arc<GameTables>, sides: &[Towers], towers_attack: bool) -> Built<Self> {
        if sides.len() == TEAM_PLAYERS {
            return Self::teams(tables, sides, towers_attack);
        }
        check_argument(sides.len() == 2, || format!("two sides' towers, got {}", sides.len()))?;
        Self::placed(tables, sides, towers_attack, true, |_| true)
    }

    /// The 1v1 arena with each side's towers that `keep` takes by their king flag; `summon` starts each
    /// king's summoner action.
    fn placed(
        tables: &Arc<GameTables>,
        sides: &[Towers],
        towers_attack: bool,
        summon: bool,
        keep: impl Fn(bool) -> bool,
    ) -> Built<Self> {
        let mut world = BattleWorld::new(TileMap::standard_1v1());
        world.load(tables)?;
        for side in [SIDE_BOTTOM, SIDE_TOP] {
            place_towers(&mut world, tables, side, &sides[side as usize], towers_attack, summon, &keep)?;
        }
        entity_holder::cleanup(&mut world);
        Ok(Standard1v1Battle {
            world,
            battle: Battle::new(BattleMode::Endless),
            towers: sides.to_vec(),
            book: PlayBook::default(),
        })
    }

    pub fn standard(tables: &Arc<GameTables>) -> Built<Self> {
        Self::at_level(tables, DEFAULT_LEVEL)
    }

    pub fn at_level(tables: &Arc<GameTables>, tower_level: i32) -> Built<Self> {
        Self::at_level_attacking(tables, tower_level, true)
    }

    pub fn at_level_attacking(tables: &Arc<GameTables>, tower_level: i32, towers_attack: bool) -> Built<Self> {
        let side = Towers {
            spawn_group: PRINCESS_TOWERS.to_owned(),
            king_level: tower_level,
            level: tower_level,
        };
        Self::new(tables, &[side.clone(), side], towers_attack)
    }

    pub fn ladder(&self) -> Option<&LadderMatch> {
        self.world.ladder.as_ref()
    }

    pub fn add_player_data(&mut self, choices: i32) -> i32 {
        if self.world.ladder.is_some() {
            panic!("a player's data is handed over before the decks are dealt");
        }
        let picked = if choices >= 1 {
            self.world.random.next(choices, "Standard1v1Battle.addPlayerData:538")
        } else {
            NO_PICK
        };
        self.book.player_data_choices.push(choices);
        self.book.player_data_picks.push(picked);
        picked
    }

    /// The seven-argument `startLadderMatch`: under the Ladder row.
    pub fn start_ladder_match(
        &mut self,
        decks: &[Vec<String>],
        player_words: [i32; 2],
        slot_flags: &[Vec<i32>],
        excluded_evolutions: &[Vec<String>],
    ) -> Built<()> {
        self.start_ladder_match_in_mode(decks, &player_words, slot_flags, excluded_evolutions, GAME_MODE)
    }

    /// The eight-argument `startLadderMatch`: under a game mode row, whose timeline and start
    /// cooldown the match runs. Four players (2v2) need a TvT row; see `LadderMatch::in_mode`.
    pub fn start_ladder_match_in_mode(
        &mut self,
        decks: &[Vec<String>],
        player_words: &[i32],
        slot_flags: &[Vec<i32>],
        excluded_evolutions: &[Vec<String>],
        game_mode: &str,
    ) -> Built<()> {
        let records = self.world.records.clone().expect("the world is loaded");
        let arena_length = self.world.tile_map.height_units();
        let ladder = LadderMatch::in_mode(
            &mut self.world.random,
            &records,
            arena_length,
            decks,
            player_words,
            slot_flags,
            excluded_evolutions,
            game_mode,
        )?;
        let players = ladder.player_count();
        self.battle.set_mode(BattleMode::Ladder);
        self.world.ladder = Some(ladder);
        let width = self.world.tile_map.width_units();
        self.world.ladder.as_mut().expect("the match").start_touchdown(&records, width)?;
        self.world.apply_global_buff_to_towers();
        self.world.start_mode_spawns();
        self.start_augment(&records, game_mode)?;
        if records.game_mode_drafts(game_mode)? {
            self.world.ladder.as_mut().expect("the match").start_after_draft();
        }
        self.book.player_words = Some(player_words.to_vec());
        for side in 0..players {
            let king = self.world.king_tower(side).expect("a king tower");
            tower_entity::make_champion_slots(&mut self.world, king);
        }
        for side in 0..players {
            let deck = self.world.ladder.as_ref().expect("the match").side(side).deck().to_vec();
            let champions = self.deck_champions(side, &deck)?;
            let king = self.world.king_tower(side).expect("a king tower");
            tower_entity::champion_deck_pass(&mut self.world, king, &champions);
        }
        Ok(())
    }

    fn queue(&mut self, name: &str, tick: i32, command: StandardCommand) -> u64 {
        let id = self.battle.queue(tick, command);
        self.book.queued_by_name.entry(name.to_owned()).or_default().push(id);
        id
    }

    /// One `battle.step()`.
    pub fn step(&mut self) {
        let mut host = host::StandardHost { world: &mut self.world, book: &mut self.book };
        self.battle.step(&mut host);
    }

    pub fn is_over(&mut self) -> bool {
        let mut host = host::StandardHost { world: &mut self.world, book: &mut self.book };
        host::is_over(&mut host, self.battle.mode())
    }
}

/// One side's towers of its spawn group, those whose king flag `keep` takes, added to the holder.
fn place_towers(
    world: &mut BattleWorld,
    tables: &GameTables,
    side: i32,
    towers: &Towers,
    towers_attack: bool,
    summon: bool,
    keep: impl Fn(bool) -> bool,
) -> Built<()> {
    let tile_map = world.tile_map;
    let objects = spawn_objects(tables.table(SPAWN_GROUPS)?.row(&towers.spawn_group)?)?;
    for (i, object) in objects.iter().enumerate() {
        let data = world.records().unit(&object.data)?;
        if !keep(data.king) {
            continue;
        }
        let x = object.x * CELL_UNITS;
        let row = object.y;
        let y = if side == SIDE_TOP { tile_map.height() - row } else { row } * CELL_UNITS;
        let level = if data.king { towers.king_level } else { towers.level };
        let name = format!("{}_{side}_{i}", data.name);
        let me = EntityRef(u32::try_from(world.slots.len()).expect("arena below u32::MAX"));
        let king = data.king;
        let entity = tower_entity::construct(world, me, data, name, side, x, y, level)?;
        if king && summon {
            summoner::start_king(world, tables, entity, &towers.spawn_group)?;
        }
        if !towers_attack {
            world.tower_mut(entity).hold_fire();
        }
        entity_holder::add(world, entity);
    }
    Ok(())
}

fn spawn_objects(group: &GameRow) -> Built<Vec<SpawnObject>> {
    if group.has(SPAWN_GROUP_MIRROR_Y) && !group.bool(SPAWN_GROUP_MIRROR_Y)? {
        return Err(Failure::unsupported(format!(
            "the spawn group {} turns {SPAWN_GROUP_MIRROR_Y} off, which is not modelled: the top \
             side's objects are placed mirrored",
            group.name()
        )));
    }
    let objects = group.value(SPAWN_GROUP_OBJECTS);
    let Some(objects) = objects.filter(|o| o.is_array() && !o.is_empty()) else {
        return Err(Failure::unsupported(format!(
            "the spawn group {} lists no {SPAWN_GROUP_OBJECTS}",
            group.name()
        )));
    };
    let mut out = Vec::new();
    for element in objects.elements() {
        let object = group.table_element(SPAWN_GROUP_OBJECTS, element)?;
        for field in SPAWN_OBJECT_FIELDS {
            if !object.has_non_null(field) {
                return Err(Failure::unsupported(format!(
                    "the spawn group {} lists an object without {field}, which the battle reads",
                    group.name()
                )));
            }
        }
        for field in object.field_names() {
            if !SPAWN_OBJECT_FIELDS.contains(&field) {
                return Err(Failure::unsupported(format!(
                    "the spawn group {} lists an object that sets {field}, which is not modelled",
                    group.name()
                )));
            }
        }
        out.push(SpawnObject {
            data: group.text_field(SPAWN_GROUP_OBJECTS, object, "Data")?,
            x: group.int_field(SPAWN_GROUP_OBJECTS, object, "x", 0)?,
            y: group.int_field(SPAWN_GROUP_OBJECTS, object, "y", 0)?,
        });
    }
    Ok(out)
}
