//! A card's try, the promises' standing and the lookups.

use std::sync::Arc;

use crsim_tables::Refusal as Unsupported;

use crate::battle::data::battle_records::BattleRecords;
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::r#match::hand::Hand;
use crate::battle::r#match::ladder_match::{self, LadderMatch};
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::r#match::mirror_item::MirrorItem;
use crate::battle::unit::battle_world::Slot;
use crate::battle::unit::standard1v1_battle::{PLAY_DELAY_TICKS, Play, Standard1v1Battle};
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;

use super::codes::{play_refusal, refused, stamp};
use super::{DROP_WINDOW, Given, Kind, PlayerCommands, Refusal, SCREEN, Standing, Tried};

fn refuse(message: String) -> ! {
    std::panic::panic_any(Unsupported::new(message))
}

/// Whether a Mirror's fs gives another try than the king's last card `last` would: the search card, the
/// listed play's item card or the cost (`fs_cost`, of `built` repeating fs) differ.
fn fs_moves(built: &MirrorItem, last: Option<&MatchCard>, fs: &str, fs_cost: i32) -> bool {
    let item_card = built.repeats.as_ref().is_some_and(|r| last.is_none_or(|l| r.name != l.name));
    last.is_none_or(|l| l.name != fs) || item_card || built.cost != fs_cost
}

impl PlayerCommands {
    pub(super) fn beyond_own_edge(&self, battle: &Standard1v1Battle, side: i32, y: i32) -> bool {
        let height = battle.world.tile_map.height_units();
        // Gotcha: the raw side test reads side 2 as the top edge; no 2v2 play has tested it.
        if side == 2 && (y < 0 || y >= height) {
            refuse(format!(
                "a side-2 play at y {y} is beyond an arena edge, and whether 2v2 side 2 owns the top \
                 or the bottom edge here is unsettled (needs a 2v2 recording of a side-2 play off the \
                 arena's edge)"
            ));
        }
        if side == 0 { y < 0 } else { y >= height }
    }

    pub(super) fn try_card_named(
        &mut self,
        battle: &mut Standard1v1Battle,
        side: i32,
        slot: i32,
        level: i32,
        name: &str,
    ) -> Tried {
        if !(0..Hand::SLOTS).contains(&slot) {
            panic!("no hand slot {slot}");
        }
        let tick = battle.battle.tick();
        let given_tick = stamp(tick);
        let run_tick = given_tick + PLAY_DELAY_TICKS;
        let deck_index = battle.world.ladder.as_ref().expect("a match").side(side).hand.slots()[slot as usize];
        if deck_index == Hand::EMPTY {
            return refused(Refusal::NotInHand, ladder_match::NOT_IN_HAND, given_tick, run_tick, 0);
        }
        if self.is_pending(battle, side, deck_index) {
            return refused(Refusal::CardPending, SCREEN, given_tick, run_tick, 0);
        }
        let gate = LadderMatch::gate(&mut battle.world, side, deck_index, 0, tick);
        if gate != 0 {
            return refused(play_refusal(gate), gate, given_tick, run_tick, 0);
        }
        let card = &battle.world.ladder.as_ref().expect("a match").side(side).deck()[deck_index as usize];
        let (mirror, variant, card_name) = (card.mirror, card.variant.is_some(), card.name.clone());
        let promised = self.promised_split(battle, side);
        let kind;
        let cost;
        let search_card;
        let mut item_card = None;
        let mut option = -1;
        if mirror {
            kind = Kind::Mirror;
            let built = self.mirror_item(battle, side, deck_index, level, name);
            let given_fs = battle.given_repeats(name);
            let last = LadderMatch::mirror_item(&battle.world, side, deck_index, level).repeats;
            // A replayed Mirror's fs is what the client's screen searched with (playback trusts the command's Mirror card).
            let item = match &given_fs {
                Some(fs) => {
                    let item = LadderMatch::mirror_item_repeating(&battle.world, side, built.clone(), fs);
                    if fs_moves(&built, last.as_ref(), fs, item.cost) {
                        self.mirror_fs_moved += 1;
                    }
                    item
                }
                None => built,
            };
            cost = item.cost;
            search_card = match &given_fs {
                Some(fs) => Some(self.records_card(battle, fs)),
                None => last.as_ref().map(|l| self.records_card(battle, &l.name)),
            };
            if given_fs.is_none()
                && let Some(repeats) = &item.repeats
                && last.as_ref().is_none_or(|l| repeats.name != l.name)
            {
                if search_card.is_none() {
                    refuse(format!(
                        "{name}: a Mirror given while its king has no last card and its item repeats \
                         a listed play is not modelled: whether the screen's search is handed the \
                         king's last card, and finds no tile, is not traced"
                    ));
                }
                item_card = Some(self.records_card(battle, &repeats.name));
            }
        } else if variant {
            kind = Kind::Variant;
            let ladder = battle.world.ladder.as_ref().expect("a match");
            option = ladder.pick_option(side, &card_name, promised[0]);
            if promised[1] > 0 && ladder.pick_option(side, &card_name, promised[0] + promised[1]) != option {
                refuse(format!(
                    "{name}: a variant card's option that the expiry of a refused play's promise \
                     decides, at a tick not traced, is not modelled"
                ));
            }
            let item = ladder.variant_item(side, deck_index, option);
            cost = item.cost;
            search_card = Some(self.records_card(battle, &item.spell));
        } else {
            kind = Kind::Card;
            let own = battle.world.ladder.as_ref().expect("a match").side(side);
            let field = own.item_field(deck_index);
            let spell = own.deck()[deck_index as usize].form_row(field);
            cost = spell.cost;
            let row = if field != 0 { &spell.name } else { &card_name };
            search_card = Some(self.records_card(battle, row));
        }
        let covered = self.covers(battle, side, cost, promised[0]);
        if promised[1] > 0 && self.covers(battle, side, cost, promised[0] + promised[1]) != covered {
            refuse(format!(
                "{name}: a play whose elixir check the expiry of a refused play's promise decides, at \
                 a tick not traced, is not modelled"
            ));
        }
        if !covered {
            return refused(Refusal::NotEnoughElixir, ladder_match::NOT_ENOUGH_ELIXIR, given_tick, run_tick, cost);
        }
        if search_card.is_none() {
            return refused(Refusal::NoTile, SCREEN, given_tick, run_tick, cost);
        }
        battle.check_giving(given_tick, side, deck_index, name);
        Tried { refused: None, deck_index, kind: Some(kind), cost, search_card, option, item_card }
    }

    pub(super) fn mirror_item(
        &self,
        battle: &mut Standard1v1Battle,
        side: i32,
        deck_index: i32,
        level: i32,
        name: &str,
    ) -> MirrorItem {
        let mut source: Option<&Given> = None;
        let mut source_standing = Standing::Released;
        for command in &self.given {
            let standing = self.standing(battle, command);
            if command.side == side && command.kind != Kind::Ability && standing != Standing::Released {
                source = Some(command);
                source_standing = standing;
            }
        }
        let Some(source) = source else {
            return LadderMatch::mirror_item(&battle.world, side, deck_index, level);
        };
        if source_standing == Standing::Dropping {
            refuse(format!(
                "{name}: a Mirror given about the tick the promise of a play of its side refused at its \
                 run is dropped, which the client may still repeat, is not modelled"
            ));
        }
        if source.kind != Kind::Card {
            refuse(format!(
                "{name}: a Mirror given while its client lists a Mirror's or variant card's play of its \
                 side as promised, whose item it would repeat, is not modelled"
            ));
        }
        let repeated = if source_standing == Standing::Waiting {
            battle.world.ladder.as_ref().expect("a match").item(side, source.deck_index)
        } else {
            self.play_named(battle, &source.name).evolution.clone().expect("a card play's item")
        };
        LadderMatch::mirror_item_of(&battle.world, side, deck_index, level, &repeated)
    }

    /// `{sure, dropping}`.
    pub(super) fn promised_split(&self, battle: &Standard1v1Battle, side: i32) -> [i32; 2] {
        let mut sure = 0;
        let mut dropping = 0;
        for command in &self.given {
            if command.side != side {
                continue;
            }
            match self.standing(battle, command) {
                Standing::Waiting | Standing::Kept => sure += command.cost,
                Standing::Dropping => dropping += command.cost,
                Standing::Released => {}
            }
        }
        [sure, dropping]
    }

    pub(super) fn standing(&self, battle: &Standard1v1Battle, command: &Given) -> Standing {
        let tick = battle.battle.tick();
        if command.run_tick >= tick {
            return Standing::Waiting;
        }
        if command.kind == Kind::Ability {
            return Standing::Released;
        }
        let Some(play) = self.command_play(battle, command) else {
            return Standing::Waiting;
        };
        if play.match_code == 0 && play.result.as_ref().is_some_and(|r| r.placed()) {
            return Standing::Released;
        }
        if tick <= command.expires_tick - DROP_WINDOW {
            return Standing::Kept;
        }
        if tick <= command.expires_tick + DROP_WINDOW { Standing::Dropping } else { Standing::Released }
    }

    pub(super) fn covers(&self, battle: &mut Standard1v1Battle, side: i32, cost: i32, set_aside: i32) -> bool {
        let whole = battle.world.ladder.as_ref().expect("a match").side(side).whole_elixir();
        (whole - set_aside).max(0) >= cost
    }

    pub(super) fn live_character(&self, battle: &Standard1v1Battle, object_id: i32) -> Option<EntityRef> {
        let world = &battle.world;
        for &entity in world.holder.entities() {
            if world.slot(entity).base().id() == object_id {
                return matches!(world.slot(entity), Slot::Character(_)).then_some(entity);
            }
        }
        None
    }

    pub(super) fn played_unit(&self, battle: &Standard1v1Battle, side: i32, unit: &str) -> Option<EntityRef> {
        for play in &battle.book.plays {
            for &made in &play.units {
                let we = battle.world.we(made);
                if we.name() == unit && we.side() == side {
                    return Some(made);
                }
            }
        }
        None
    }

    pub(super) fn find_play<'b>(&self, battle: &'b Standard1v1Battle, name: &str) -> Option<&'b Play> {
        battle.book.plays.iter().map(|p| &**p).find(|p| p.name == name)
    }

    /// `find_play(command.name)` through the command's hint; the first match stays first as plays only grow.
    fn command_play<'b>(&self, battle: &'b Standard1v1Battle, command: &Given) -> Option<&'b Play> {
        let plays = &battle.book.plays;
        if let Some(play) = command.play.get().and_then(|i| plays.get(i)).filter(|p| *p.name == *command.name) {
            return Some(play);
        }
        let index = plays.iter().position(|p| *p.name == *command.name)?;
        command.play.set(index);
        Some(&plays[index])
    }

    pub(super) fn play_named<'b>(&self, battle: &'b Standard1v1Battle, name: &str) -> &'b Play {
        self.find_play(battle, name).unwrap_or_else(|| panic!("{name} has not run"))
    }

    pub(super) fn check_name_new(&self, _battle: &Standard1v1Battle, name: &str) {
        for command in &self.given {
            if *command.name == *name {
                panic!("{name} is given already");
            }
        }
    }

    pub(super) fn records<'b>(&self, battle: &'b Standard1v1Battle) -> &'b BattleRecords {
        battle.world.records()
    }

    /// `records().card(name)`, a missing row as a panic.
    pub(super) fn records_card(&self, battle: &Standard1v1Battle, name: &str) -> Arc<DeployCard> {
        thrown(self.records(battle).card(name))
    }
}
