//! Card plays, ability uses, their tries, withdrawal and the
//! promised costs.

use std::sync::Arc;

use crsim_tables::Refusal as Unsupported;

use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::deploy::map_check;
use crate::battle::unit::ability_command;
use crate::battle::unit::champion_controller;
use crate::battle::unit::standard1v1_battle::{PLAY_DELAY_TICKS, PROMISE_TICKS, Standard1v1Battle};
use crate::battle::unit::tower_entity;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::grid_entities::EntityRef;

use super::codes::{ability_refusal, stamp};
use super::{Given, Giving, Kind, PlayerCommands, Refusal, SCREEN, Standing};

fn refuse(message: String) -> ! {
    std::panic::panic_any(Unsupported::new(message))
}

impl PlayerCommands {
    #[allow(clippy::too_many_arguments)]
    pub fn play_card(
        &mut self,
        battle: &mut Standard1v1Battle,
        side: i32,
        slot: i32,
        level: i32,
        x: i32,
        y: i32,
        name: &str,
    ) -> Giving {
        self.check_name_new(battle, name);
        if self.beyond_own_edge(battle, side, y) {
            let given_tick = stamp(battle.battle.tick());
            return Giving::without_point(Refusal::NoTile, SCREEN, given_tick, given_tick + PLAY_DELAY_TICKS, 0);
        }
        let tried = self.try_card_named(battle, side, slot, level, name);
        if let Some(refused) = tried.refused {
            return refused;
        }
        let tick = battle.battle.tick();
        let given_tick = stamp(tick);
        let run_tick = given_tick + PLAY_DELAY_TICKS;
        let search_card = tried.search_card.clone().expect("a tried card's search card");
        let tile = battle.search_placement(&search_card, side, x, y);
        if let Some(item_card) = &tried.item_card
            && tile != battle.search_placement(item_card, side, x, y)
        {
            refuse(format!(
                "{name}: a Mirror whose item repeats a listed play, dropped where that play's card and \
                 the king's last card are placed on different tiles, is not modelled: which of the two \
                 the screen's search is handed is not traced"
            ));
        }
        let Some(tile) = tile else {
            return Giving::without_point(Refusal::NoTile, SCREEN, given_tick, run_tick, tried.cost);
        };
        let px = tile[0];
        let py = tile[1];
        if map_check::check(battle.world.tile_map, &search_card, px, py) != map_check::OK {
            panic!("{name}: the map check refuses the tile the search found");
        }
        let ladder = battle.world.ladder.as_ref().expect("a match");
        let card = ladder.side(side).deck()[tried.deck_index as usize].name.clone();
        let kind = tried.kind.expect("a tried card's kind");
        match kind {
            Kind::Mirror => battle.play_mirror_given(given_tick, run_tick, &card, level, side, px, py, name),
            Kind::Variant => {
                battle.play_variant_given(given_tick, run_tick, &card, tried.option, level, side, px, py, name)
            }
            _ => {
                let card = self.records_card(battle, &card);
                battle.play_card(given_tick, run_tick, card, level, side, px, py, name);
            }
        }
        self.given.push(Given {
            side,
            kind,
            deck_index: tried.deck_index,
            name: name.to_owned(),
            run_tick,
            expires_tick: tick + PROMISE_TICKS,
            cost: tried.cost,
            play: Default::default(),
        });
        Giving { refusal: Refusal::None, code: 0, given_tick, run_tick, cost: tried.cost, x: px, y: py }
    }

    pub fn try_card(&mut self, battle: &mut Standard1v1Battle, side: i32, slot: i32, level: i32) -> Giving {
        let tried = self.try_card_named(battle, side, slot, level, &format!("a play of slot {slot}"));
        if let Some(refused) = tried.refused {
            return refused;
        }
        let given_tick = stamp(battle.battle.tick());
        Giving::without_point(Refusal::None, 0, given_tick, given_tick + PLAY_DELAY_TICKS, tried.cost)
    }

    pub fn search_cards(
        &mut self,
        battle: &mut Standard1v1Battle,
        side: i32,
        slot: i32,
        level: i32,
    ) -> Vec<Arc<DeployCard>> {
        let tried = self.try_card_named(battle, side, slot, level, &format!("a play of slot {slot}"));
        if tried.refused.is_some() {
            return Vec::new();
        }
        let search = tried.search_card.expect("a tried card's search card");
        match tried.item_card {
            None => vec![search],
            Some(item) => vec![search, item],
        }
    }

    pub fn use_ability(&mut self, battle: &mut Standard1v1Battle, side: i32, unit: &str, name: &str) -> Giving {
        self.check_name_new(battle, name);
        let tried = self.try_ability_named(battle, side, unit, name);
        if !tried.given() {
            return tried;
        }
        battle.use_ability_by_unit(tried.run_tick, side, unit, name);
        self.ability_given(battle, side, name, &tried);
        tried
    }

    /// The `given.add(new Given(side, ABILITY, ..))` both useAbility overloads make.
    fn ability_given(&mut self, battle: &Standard1v1Battle, side: i32, name: &str, tried: &Giving) {
        self.given.push(Given {
            side,
            kind: Kind::Ability,
            deck_index: -1,
            name: name.to_owned(),
            run_tick: tried.run_tick,
            expires_tick: battle.battle.tick() + PROMISE_TICKS,
            cost: tried.cost,
            play: Default::default(),
        });
    }

    pub fn try_ability(&mut self, battle: &mut Standard1v1Battle, side: i32, unit: &str) -> Giving {
        self.try_ability_named(battle, side, unit, &format!("an ability command naming {unit}"))
    }

    pub fn use_ability_by_id(
        &mut self,
        battle: &mut Standard1v1Battle,
        side: i32,
        object_id: i32,
        name: &str,
    ) -> Giving {
        self.check_name_new(battle, name);
        let tried = self.try_ability_by_id_named(battle, side, object_id, name);
        if !tried.given() {
            return tried;
        }
        battle.use_ability_by_id(tried.run_tick, side, object_id, name);
        self.ability_given(battle, side, name, &tried);
        tried
    }

    pub fn try_ability_by_id(&mut self, battle: &mut Standard1v1Battle, side: i32, object_id: i32) -> Giving {
        self.try_ability_by_id_named(battle, side, object_id, &format!("an ability command naming the object {object_id}"))
    }

    pub fn champion_unit(&self, battle: &mut Standard1v1Battle, side: i32, slot: i32) -> Option<EntityRef> {
        let king = battle.world.king_tower(side).expect("a king tower");
        let world = &battle.world;
        let controller = tower_entity::champion_slot(world, king, slot + 1);
        let champion = controller.and_then(|c| c.champion.clone());
        let index = controller.map_or(-1, |c| c.deploy_index);
        let champion = champion.filter(|c| c.ability.is_some())?;
        if index >= 0 {
            let ability = &champion.ability.as_ref().expect("an ability").name;
            for play in &battle.book.plays {
                if play.side != side {
                    continue;
                }
                for &unit in &play.units {
                    let data = world.we(unit).data.ability.as_ref();
                    let character = world.ch(unit);
                    if character.deploy_index == index && !character.clone && data.is_some_and(|d| d.name == *ability) {
                        return Some(unit);
                    }
                }
            }
        }
        let controller = controller.expect("a champion's slot");
        world
            .holder
            .entities()
            .iter()
            .find(|&&entity| world.as_ch(entity).is_some() && champion_controller::follows(world, controller, entity))
            .copied()
    }

    fn try_ability_named(&mut self, battle: &mut Standard1v1Battle, side: i32, unit: &str, name: &str) -> Giving {
        let named = self.played_unit(battle, side, unit);
        self.try_ability_on(battle, side, named, ability_command::NO_CHAMPION, name)
    }

    fn try_ability_by_id_named(
        &mut self,
        battle: &mut Standard1v1Battle,
        side: i32,
        object_id: i32,
        name: &str,
    ) -> Giving {
        let king = battle.world.king_tower(side).expect("a king tower");
        let missing = if HitPoints::alive_of(battle.world.we(king).hit_points.as_ref()) {
            ability_command::NO_CHAMPION
        } else {
            ability_command::KING_GONE
        };
        let named = self.live_character(battle, object_id);
        self.try_ability_on(battle, side, named, missing, name)
    }

    fn try_ability_on(
        &mut self,
        battle: &mut Standard1v1Battle,
        side: i32,
        named: Option<EntityRef>,
        missing: i32,
        name: &str,
    ) -> Giving {
        let given_tick = stamp(battle.battle.tick());
        let run_tick = given_tick + PLAY_DELAY_TICKS;
        let Some(named) = named else {
            return Giving::without_point(ability_refusal(missing), missing, given_tick, run_tick, 0);
        };
        let promised = self.promised_split(battle, side);
        let code = ability_command::try_gates(&mut battle.world, side, named, promised[0]);
        if promised[1] > 0 && ability_command::try_gates(&mut battle.world, side, named, promised[0] + promised[1]) != code {
            refuse(format!(
                "{name}: an ability command whose giving the expiry of a refused play's promise \
                 decides, at a tick not traced, is not modelled"
            ));
        }
        let cost = battle.world.we(named).data.ability.as_ref().map_or(0, |a| a.mana_cost);
        if code != ability_command::OK {
            return Giving::without_point(ability_refusal(code), code, given_tick, run_tick, cost);
        }
        Giving::without_point(Refusal::None, 0, given_tick, run_tick, cost)
    }

    pub fn withdraw(&mut self, battle: &mut Standard1v1Battle, name: &str) {
        battle.withdraw(name);
        self.given.retain(|command| command.name != name);
    }

    pub fn promised(&self, battle: &Standard1v1Battle, side: i32) -> i32 {
        let promised = self.promised_split(battle, side);
        promised[0] + promised[1]
    }

    pub fn is_pending(&self, battle: &Standard1v1Battle, side: i32, deck_index: i32) -> bool {
        for command in &self.given {
            if command.side == side
                && command.kind != Kind::Ability
                && command.deck_index == deck_index
                && self.standing(battle, command) == Standing::Waiting
            {
                return true;
            }
        }
        false
    }
}
