//! ScenarioWriter's document parts: a side's deck and towers, the players' data, and a play's or an
//! ability command's entry.

use serde_json::Value;

use super::rows::id;
use super::{Node, SUPPORT_CARDS, ScenarioWriter, json, pins, players, put};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::replay::command_types::CommandTypes;
use crate::battle::replay::npc_deck::bracket_list;
use crate::battle::replay::replay_format::{self, ReplayFormat};
use crate::battle::replay::replay_scenario::{
    BUILT_TOWER_SELECTIONS, KING_LEVEL, NO_EMOTES, NO_EMOTES_CHOICES, RARITIES, SUPPORT_RARITIES,
};
use crate::battle::replay::scenario_plan::{Ability, Play, ScenarioPlan};

impl ScenarioWriter {
    /// A side's deck: its cards with their level indices and slot flags, and its towers, the
    /// selection whose `spawn_group_column` names the plan's spawn group.
    pub(super) fn deck(
        &self,
        plan: &ScenarioPlan,
        side: usize,
        format: &ReplayFormat,
        spawn_group_column: &str,
    ) -> Built<Node> {
        let mut deck = Node::new();
        let mut cards = Vec::new();
        let names = &plan.decks[side];
        for index in 0..names.len() {
            if names[index].is_empty() {
                cards.push(Value::Object(Node::new()));
                continue;
            }
            let card = self.deck_card(&names[index])?;
            let level = plan.deck_levels[side][index];
            let relative = self.tables.table(RARITIES)?.row(&card.string("Rarity")?)?.int_value("RelativeLevel")?;
            let level_index = level - relative - 1;
            if level_index < 0 {
                return Err(Failure::unsupported(format!(
                    "side {side}'s {} at level {level}, below its rarity's first level, which a \
                     replay's level index cannot carry",
                    card.name()
                )));
            }
            let mut entry = Node::new();
            put(&mut entry, "d", self.deck_card_id(card.name())?);
            put(&mut entry, "l", level_index);
            let flags = plan.slot_flags[side][index];
            if flags != 0 {
                put(&mut entry, "el", flags);
            }
            cards.push(Value::Object(entry));
        }
        deck.insert("sp".to_owned(), Value::Array(cards));
        let towers = &plan.towers[side];
        let mut selection = None;
        for row in self.tables.table(SUPPORT_CARDS)?.rows() {
            if BUILT_TOWER_SELECTIONS.contains(&row.name()) && towers.spawn_group == row.string(spawn_group_column)? {
                selection = Some(row);
                break;
            }
        }
        let Some(selection) = selection else {
            return Err(Failure::unsupported(format!(
                "side {side}'s towers of spawn group {}, which no tower selection a replay can name \
                 places",
                towers.spawn_group
            )));
        };
        let rarity = self.tables.table(SUPPORT_RARITIES)?.row(&selection.string("Rarity")?)?;
        let level_index = towers.level - rarity.int_value("RelativeLevel")? - 1;
        if level_index < 0 || level_index >= rarity.int_value("LevelCount")? {
            return Err(Failure::unsupported(format!(
                "side {side}'s towers at level {}, outside the levels of the tower selection's \
                 rarity {}",
                towers.level,
                rarity.name()
            )));
        }
        let mut tower = Node::new();
        put(&mut tower, "d", id(self.tables.table(SUPPORT_CARDS)?, selection));
        put(&mut tower, "l", level_index);
        pins(&mut tower, &format.selection_pins)?;
        deck.insert("sc".to_owned(), Value::Array(vec![Value::Object(tower)]));
        Ok(deck)
    }

    /// The players' data: with each side's king level and excluded evolutions where the format
    /// carries them, else one entry with no emotes listed per player's data.
    pub(super) fn player_data(&self, plan: &ScenarioPlan, format: &ReplayFormat) -> Built<Vec<Value>> {
        let version = self.tables.version();
        for (side, excluded) in plan.excluded_evolutions.iter().enumerate().take(players(plan)) {
            if !excluded.is_empty() && !format.excluded_evolutions {
                return Err(Failure::unsupported(format!(
                    "side {side}'s excluded evolutions {}, where a replay of data version {version} \
                     lists none",
                    bracket_list(excluded)
                )));
            }
        }
        for &choices in &plan.player_data_choices {
            if choices != NO_EMOTES_CHOICES {
                return Err(Failure::unsupported(format!(
                    "a player's data of {choices} choices, where a replay's data of a player lists \
                     {NO_EMOTES_CHOICES}"
                )));
            }
        }
        let mut entries = Vec::new();
        if format.king_level_from_player_data() {
            if plan.player_data_choices.len() != players(plan) {
                return Err(Failure::unsupported(format!(
                    "{} players' data, where a replay of data version {version} holds one per side",
                    plan.player_data_choices.len()
                )));
            }
            for side in 0..players(plan) {
                let Value::Object(entry) = json(NO_EMOTES)? else {
                    unreachable!("NO_EMOTES is an object");
                };
                let mut written = Node::new();
                put(&mut written, replay_format::KING_LEVEL_FIELD, plan.towers[side].king_level);
                written.extend(entry);
                let excluded = &plan.excluded_evolutions[side];
                if !excluded.is_empty() {
                    let mut listed = Vec::new();
                    for row in excluded {
                        listed.push(Value::from(self.repeated_id(row)?));
                    }
                    written.insert(replay_format::EXCLUDED_EVOLUTIONS_FIELD.to_owned(), Value::Array(listed));
                }
                entries.push(Value::Object(written));
            }
            return Ok(entries);
        }
        for (side, towers) in plan.towers.iter().enumerate().take(players(plan)) {
            let king = towers.king_level;
            if king != KING_LEVEL {
                return Err(Failure::unsupported(format!(
                    "side {side}'s king at level {king}, where a replay of data version {version} \
                     stands it at {KING_LEVEL}"
                )));
            }
        }
        for _ in 0..plan.player_data_choices.len() {
            entries.push(json(NO_EMOTES)?);
        }
        Ok(entries)
    }

    /// `play(play, plan, types)`: a play's command entry.
    pub(super) fn play_command(&self, play: &Play, plan: &ScenarioPlan, types: &CommandTypes) -> Built<Node> {
        let mut command = Node::new();
        put(&mut command, "ct", types.play);
        let mut body = Node::new();
        put(&mut body, "t", play.given_tick);
        put(&mut body, "t2", play.run_tick);
        put(&mut body, "idHi", plan.accounts[play.side as usize][0]);
        put(&mut body, "idLo", plan.accounts[play.side as usize][1]);
        put(&mut body, "px", play.x);
        put(&mut body, "py", play.y);
        put(&mut body, "sid", -1);
        let mut item = Node::new();
        put(&mut item, "os", self.deck_card_id(&play.card)?);
        if let Some(repeats) = &play.repeats {
            put(&mut item, "fs", repeats.id);
        }
        put(&mut item, "pd", play.item);
        body.insert("sel".to_owned(), Value::Object(item));
        command.insert("c".to_owned(), Value::Object(body));
        Ok(command)
    }
}

/// `ability(ability, plan, types)`: an ability command's entry.
pub(super) fn ability_command(ability: &Ability, plan: &ScenarioPlan, types: &CommandTypes) -> Node {
    let mut command = Node::new();
    put(&mut command, "ct", types.ability);
    let mut body = Node::new();
    put(&mut body, "t", ability.given_tick);
    put(&mut body, "t2", ability.run_tick);
    put(&mut body, "idHi", plan.accounts[ability.side as usize][0]);
    put(&mut body, "idLo", plan.accounts[ability.side as usize][1]);
    put(&mut body, "cgid", ability.object_id);
    command.insert("c".to_owned(), Value::Object(body));
    command
}
