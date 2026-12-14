// Native-derived.
//! A best-of round's arena: libg rebuilds it each round with the kings alone (FUN_00e1d46c); a side's
//! princess towers stand from its deck pick (FUN_00e24f78 → FUN_00e14204), in pick order, and so does
//! its king's summoner action (17.456's Royal Chef: natives 152755, 182406).

use std::sync::Arc;

use crsim_tables::battle::data::game_tables::GameTables;

use crate::battle::data::failure::Built;
use crate::battle::entity_holder;
use crate::battle::unit::tower_entity;

use super::{Standard1v1Battle, Towers, place_towers, summoner};

impl Standard1v1Battle {
    pub fn kings_only(tables: &Arc<GameTables>, sides: &[Towers]) -> Built<Self> {
        Self::placed(tables, sides, true, false, |king| king)
    }

    /// Whether a pick of `spawn_group` brings a summoner action with it rather than a king row of its own.
    pub fn summons_with_pick(tables: &GameTables, spawn_group: &str) -> Built<bool> {
        Ok(summoner::summoner_action(tables, spawn_group)?.is_some())
    }

    /// A deck pick: the side's deck from now (`LadderMatch::pick_deck`), its princess towers, king's
    /// summoner action and champions.
    pub fn pick_deck(
        &mut self,
        tables: &Arc<GameTables>,
        side: i32,
        names: &[String],
        slot_flags: &[i32],
        towers: &Towers,
        word: i32,
    ) -> Built<()> {
        place_towers(&mut self.world, tables, side, towers, true, false, |king| !king)?;
        entity_holder::cleanup(&mut self.world);
        let records = Arc::clone(self.world.records.as_ref().expect("the world is loaded"));
        let ladder = self.world.ladder.as_mut().expect("the match started");
        ladder.pick_deck(&mut self.world.random, &records, side, names, slot_flags, word)?;
        let deck = self.world.ladder.as_ref().expect("the match started").side(side).deck().to_vec();
        let champions = self.deck_champions(side, &deck)?;
        let king = self.world.king_tower(side).expect("a king tower");
        summoner::start_king(&mut self.world, tables, king, &towers.spawn_group)?;
        tower_entity::champion_deck_pass(&mut self.world, king, &champions);
        Ok(())
    }
}
