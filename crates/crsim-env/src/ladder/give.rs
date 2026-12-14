//! A seat's action given through the player's commands, and the champion unit an ability names.

use std::sync::Arc;

use crsim_core::battle::unit::player_commands::Giving;
use crsim_core::battle::unit::tower_entity;
use crsim_core::pathfinding::grid_entities::EntityRef;

use super::LadderEnv;
use super::records::{AbilityWaiting, Given, Waiting};
use crate::fault::{CoreFailure, core_or_unsupported};
use crate::out::Out;
use crate::schema::{self, ACTIONS, COLS, TILES, WAIT};

impl LadderEnv {
    pub fn apply(&mut self, out: &Out<'_>, side: i32, action: i32) {
        self.last_refusal[side as usize] = schema::REFUSAL_NONE;
        if action == WAIT {
            return;
        }
        if !(1..ACTIONS).contains(&action) || !out.open(side, action) {
            self.refuse(side, schema::REFUSAL_MASKED);
            return;
        }
        if schema::is_ability(action) {
            self.use_ability(side, schema::ability_slot(action));
            return;
        }
        let slot = (action - 1) / TILES;
        let tile = (action - 1) % TILES;
        let x = schema::game_x(side, tile % COLS);
        let y = schema::game_y(side, tile / COLS);
        // Named as a replay of the battle names its commands, by their order.
        let name = self.next_command_name();
        match self.give_play(side, slot, x, y, &name) {
            Err(_) => {
                // A giving the battle core does not model: nothing was sent, as for a refusal.
                self.not_modelled += 1;
                self.refuse(side, schema::REFUSAL_NOT_MODELLED);
            }
            Ok(giving) if !giving.given() => self.refuse(side, schema::refusal_code(giving.refusal)),
            Ok(_) => {}
        }
    }

    pub fn next_command_name(&self) -> String {
        format!("cmd{}", self.battle().book.commands.len() as i32 + self.withdrawn)
    }

    /// `givePlay`: `Err` for a giving the core refuses as not modelled.
    pub fn give_play(&mut self, side: i32, slot: i32, x: i32, y: i32, name: &str) -> Result<Giving, CoreFailure> {
        let own = self.ladder().side(side);
        let deck_index = own.hand.slots()[slot as usize];
        let level = if deck_index < 0 { self.shared.config.level } else { self.level(side, deck_index) };
        let standard = self.standard.as_mut().expect("a battle");
        let commands = &mut self.commands;
        let giving = core_or_unsupported(|| commands.play_card(standard, side, slot, level, x, y, name))?;
        if giving.given() {
            let card = self.ladder().side(side).deck()[deck_index as usize].name.clone();
            self.track_play(name, side, &card, giving.x, giving.y, giving.run_tick);
        }
        Ok(giving)
    }

    pub fn track_play(&mut self, name: &str, side: i32, card: &str, x: i32, y: i32, run_tick: i32) {
        self.given_cards.insert(name.to_owned(), card.to_owned());
        self.given_at.insert(name.to_owned(), Given { side, decision: self.episode_step });
        let card = self.shared.vocabulary.id(card);
        self.waiting.push(Waiting { name: name.to_owned(), side, card, x, y, run_tick });
    }

    pub fn track_ability(&mut self, name: &str, side: i32, slot: i32, run_tick: i32) {
        self.given_at.insert(name.to_owned(), Given { side, decision: self.episode_step });
        self.ability_waiting.push(AbilityWaiting { name: name.to_owned(), side, slot, run_tick });
    }

    fn use_ability(&mut self, side: i32, slot: i32) {
        let Some(unit) = self.find_ability_unit(side, slot) else {
            self.refuse(side, schema::REFUSAL_MASKED);
            return;
        };
        let name = self.next_command_name();
        let object_id = self.battle().world.base_id(unit);
        match self.give_ability(side, slot, object_id, &name) {
            Err(_) => {
                self.not_modelled += 1;
                self.refuse(side, schema::REFUSAL_NOT_MODELLED);
            }
            Ok(giving) if !giving.given() => self.refuse(side, schema::refusal_code(giving.refusal)),
            Ok(_) => {}
        }
    }

    pub fn give_ability(&mut self, side: i32, slot: i32, object_id: i32, name: &str) -> Result<Giving, CoreFailure> {
        let standard = self.standard.as_mut().expect("a battle");
        let commands = &mut self.commands;
        let giving = core_or_unsupported(|| commands.use_ability_by_id(standard, side, object_id, name))?;
        if giving.given() {
            self.track_ability(name, side, slot, giving.run_tick);
        }
        Ok(giving)
    }

    /// The unit a seat's ability action of a champion slot names now, if any.
    pub fn ability_entity(&mut self, seat: i32, slot: i32) -> Option<EntityRef> {
        self.find_ability_unit(seat, slot)
    }

    pub(crate) fn find_ability_unit(&mut self, seat: i32, slot: i32) -> Option<EntityRef> {
        let standard = self.standard.as_mut().expect("a battle");
        let king = standard.world.king_tower(seat).expect("a king tower");
        let controller = tower_entity::champion_slot(&standard.world, king, slot + 1);
        let champion = controller.and_then(|c| c.champion.clone());
        let index = controller.map_or(-1, |c| c.deploy_index);
        let champion = champion.filter(|c| c.ability.is_some())?;
        let (s, k) = (seat as usize, slot as usize);
        if index < 0 {
            return self.commands.champion_unit(standard, seat, slot);
        }
        if let (Some(unit), Some(cached)) = (self.ability_units[s][k], &self.ability_champions[s][k])
            && Arc::ptr_eq(cached, &champion)
            && self.ability_indices[s][k] == index
        {
            return Some(unit);
        }
        let unit = self.commands.champion_unit(standard, seat, slot);
        if unit.is_some() {
            self.ability_units[s][k] = unit;
            self.ability_champions[s][k] = Some(champion);
            self.ability_indices[s][k] = index;
        }
        unit
    }
}
