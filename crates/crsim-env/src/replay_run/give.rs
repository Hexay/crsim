//! Giving a replay's commands as its players gave them, or queueing them as recorded.

use std::sync::Arc;

use crsim_core::battle::data::client_17_456;
use crsim_core::battle::deploy::deploy_card::DeployCard;
use crsim_core::battle::r#match::hand::Hand;
use crsim_core::battle::r#match::ladder_match::LadderMatch;
use crsim_core::battle::replay::replay_scenario::ReplayScenario;
use crsim_core::battle::replay::scenario_plan::{Ability, Play};
use crsim_core::battle::unit::standard1v1_battle::{GivenItem, Standard1v1Battle};

use super::{Gave, Hooks, Run};
use crate::fault::{built, core, env_error};
use crate::schema::ABILITY_SLOTS;

impl Run {
    pub(super) fn give_play(&mut self, play: &Play, hooks: &mut impl Hooks) -> Gave {
        let side = play.side;
        let deck_index = self.plan.decks[side as usize].iter().position(|c| *c == play.card).map_or(-1, |i| i as i32);
        let promised = self.env.commands().promised(self.env.battle(), side);
        let ladder = self.env.battle().ladder().expect("a match");
        let card = &ladder.side(side).deck()[deck_index as usize];
        let option_known = card.variant.is_none()
            || Some(ladder.pick_option(side, &card.name, promised)) == play.option.as_ref().map(|o| o.index);
        let searched = search_card(self.env.battle(), side, deck_index, play);
        hooks.play(self, play, deck_index, option_known, searched.as_deref());
        let name = format!("cmd{}", play.index);
        self.give_item(play, &name);
        let slot_now = hand_slot(self.env.battle().ladder().expect("a match"), side, deck_index);
        let sent = searched.as_ref().and_then(|s| self.env.battle().search_placement(s, side, play.x, play.y));
        let gave = if slot_now < 0 || !option_known {
            Gave::RefusedAtGiving
        } else if !sent.is_some_and(|s| s[0] == play.x && s[1] == play.y) {
            Gave::PointMoved
        } else {
            match self.env.give_play(side, slot_now, play.x, play.y, &name) {
                Err(_) => Gave::NotModelled,
                Ok(giving) if giving.given() => {
                    if giving.given_tick != play.given_tick
                        || giving.run_tick != play.run_tick
                        || giving.x != play.x
                        || giving.y != play.y
                    {
                        env_error(format!("{name} was given as {giving:?}, the replay records {play:?}"));
                    }
                    return Gave::Given;
                }
                Ok(_) => Gave::RefusedAtGiving,
            }
        };
        self.as_recorded[side as usize].push([play.given_tick, play.run_tick]);
        self.queue_as_recorded(play, &name);
        gave
    }

    pub(super) fn give_ability(&mut self, ability: &Ability, hooks: &mut impl Hooks) -> Gave {
        let side = ability.side;
        let mut found = None;
        for k in 0..ABILITY_SLOTS {
            if let Some(unit) = self.env.ability_entity(side, k)
                && self.env.battle().world.base_id(unit) == ability.object_id
            {
                found = Some((k, unit));
                break;
            }
        }
        hooks.ability(self, ability, found.map(|(k, _)| k));
        let name = format!("cmd{}", ability.index);
        let mut gave = Gave::RefusedAtGiving;
        if let Some((slot, unit)) = found {
            let id = self.env.battle().world.base_id(unit);
            match self.env.give_ability(side, slot, id, &name) {
                Err(_) => gave = Gave::NotModelled,
                Ok(giving) if giving.given() => {
                    if giving.given_tick != ability.given_tick || giving.run_tick != ability.run_tick {
                        env_error(format!("{name} was given as {giving:?}, the replay records {ability:?}"));
                    }
                    return Gave::Given;
                }
                Ok(_) => {}
            }
        }
        self.as_recorded[side as usize].push([ability.given_tick, ability.run_tick]);
        let battle = self.env.battle_mut();
        core(|| battle.use_ability_given(ability.given_tick, ability.run_tick, side, ability.object_id, &name));
        if let Some((slot, _)) = found {
            self.env.track_ability(&name, side, slot, ability.run_tick);
        }
        gave
    }

    /// The replayed command's item, as `replay_battle` gives it (playback trusts the
    /// command's Mirror card).
    fn give_item(&mut self, play: &Play, name: &str) {
        let battle = self.env.battle_mut();
        if play.option.is_none() && client_17_456::plays(battle.world.records().tables().version()) {
            let repeats = play.repeats.as_ref().map(|r| r.name.clone());
            battle.give_item(name, GivenItem { field: ReplayScenario::evolution_field(play.item), repeats });
        }
    }

    fn queue_as_recorded(&mut self, play: &Play, name: &str) {
        let battle = self.env.battle_mut();
        let (given, run, level, side, x, y) = (play.given_tick, play.run_tick, play.level, play.side, play.x, play.y);
        core(|| {
            if play.repeats.is_some() {
                battle.play_mirror_given(given, run, &play.card, level, side, x, y, name);
            } else if let Some(option) = &play.option {
                battle.play_variant_given(given, run, &play.card, option.index, level, side, x, y, name);
            } else {
                battle.play(given, run, &play.card, level, side, x, y, name);
            }
        });
        self.env.track_play(name, side, &play.card, x, y, run);
    }
}

pub fn hand_slot(ladder: &LadderMatch, side: i32, deck_index: i32) -> i32 {
    let slots = ladder.side(side).hand.slots();
    slots.iter().position(|&s| s != Hand::EMPTY && s == deck_index).map_or(-1, |k| k as i32)
}

/// The card the play's placement is searched with: a Mirror's repeated card, a variant's spell,
/// an evolution's or hero's form, else the card.
pub fn search_card(battle: &Standard1v1Battle, side: i32, deck_index: i32, play: &Play) -> Option<Arc<DeployCard>> {
    let w = &battle.world;
    let ladder = battle.ladder().expect("a match");
    let records = w.records();
    let card = &ladder.side(side).deck()[deck_index as usize];
    if card.mirror {
        if let Some(fs) = &play.repeats {
            return Some(core(|| built(records.card(&fs.name))));
        }
        let last = LadderMatch::mirror_item(w, side, deck_index, play.level).repeats;
        return last.map(|l| core(|| built(records.card(&l.name))));
    }
    if card.variant.is_some() {
        let option = play.option.as_ref().expect("a variant play's option").index;
        let spell = ladder.variant_item(side, deck_index, option).spell;
        return Some(core(|| built(records.card(&spell))));
    }
    let item = ladder.item(side, deck_index);
    let name = if item.field != 0 { item.spell.name } else { card.name.clone() };
    Some(core(|| built(records.card(&name))))
}
