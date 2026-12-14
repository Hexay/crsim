// Native-derived.
//! The battle's side of the Augment component (`match::augment`): its start at pick end, the first step's tower
//! buffs, a paused step, the wave pass before an unpaused step's work, the deck swap of a resolved offer, and the
//! commands it adds (a selection, a play of a swapped card).

use crsim_tables::Refusal;

use crate::battle::battle::Battle;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::card_records;
use crate::battle::data::failure::Built;
use crate::battle::r#match::augment::{Applied, Augment, config};
use crate::battle::unit::world_entity::thrown;

use super::super::battle_world::BattleWorld;
use super::Standard1v1Battle;
use super::commands::{PlayBook, StandardCommand};

impl Standard1v1Battle {
    /// Under a row with an Augment component: its pools from the match's (drafted) decks.
    pub(super) fn start_augment(&mut self, records: &BattleRecords, game_mode: &str) -> Built<()> {
        let Some(config) = config::config(records, game_mode)? else { return Ok(()) };
        let ladder = self.world.ladder.as_ref().expect("the match");
        let decks: Vec<Vec<String>> = (0..ladder.player_count())
            .map(|side| ladder.side(side).deck().iter().map(|c| c.name.clone()).collect())
            .collect();
        self.world.augment = Some(Augment::start(config, &decks)?);
        Ok(())
    }

    /// A ct 163 command: the side's augment selection, run on `tick`.
    pub fn select_augment(&mut self, tick: i32, side: i32, index: i32, name: &str) {
        self.queue(name, tick, StandardCommand::AugmentSelect { side, index });
    }

    /// A play of `new_spell`, an augment of the deck card `old_spell`, at the `cost` the command's item carries; it
    /// runs from that card's slot whatever the side's swaps put there (`slot_of`).
    #[allow(clippy::too_many_arguments)]
    pub fn play_augmented(&mut self, given: i32, tick: i32, (old_spell, new_spell, cost): (&str, &str, i32), level: i32, side: i32, x: i32, y: i32, name: &str) {
        super::plays::check_delay(given, tick, name);
        let swap = (old_spell.to_owned(), new_spell.to_owned());
        let command = StandardCommand::AugmentedPlay { given, swap, cost, level, side, x, y, name: name.to_owned() };
        self.queue(name, tick, command);
    }
}

/// Battle time: the step count less the steps spent paused.
pub(super) fn battle_tick(world: &BattleWorld, tick: i32) -> i32 {
    world.augment.as_ref().map_or(tick, |a| tick - a.paused_steps())
}

// Natives 20261208-211536 and 20261208-211751: a play of GoblinHut2 over a slot holding GoblinHut3, of Arrows2 over a
// plain Arrows, and of a plain Vines over Vines2 each cast the named card; the slot keeps its own card.
/// The deck index a play of `card` runs from: the card's own slot, else under an Augment component the slot holding
/// any card of its family (libg plays the item's slot with the command's data, unchecked against the swaps). With
/// `augment_plays_checked` that second slot refuses: a server's commands always match its swaps, so a walked replay
/// that plays one has already diverged.
pub(super) fn slot_of(world: &BattleWorld, side: i32, card: &str) -> i32 {
    let ladder = world.ladder.as_ref().expect("a match");
    if let Some(index) = ladder.slot_index(side, &[card]) {
        return index;
    }
    let family = world.augment.as_ref().map(|a| a.family(card)).unwrap_or_default();
    match ladder.slot_index(side, &family) {
        Some(index) if world.augment_plays_checked => {
            let held = &ladder.side(side).deck()[index as usize].name;
            std::panic::panic_any(Refusal::new(format!("diverged: side {side} plays {card} from its {held}")))
        }
        Some(index) => index,
        None => ladder.deck_index(side, card),
    }
}

pub(super) fn paused(world: &BattleWorld) -> bool {
    world.augment.as_ref().is_some_and(Augment::paused)
}

/// A paused step: commands run (a play lands, its units wait unticked), then the pause and the offers' timers.
pub(super) fn paused_step(world: &mut BattleWorld) {
    let applied = thrown(world.augment.as_mut().expect("an augment").paused_step());
    apply(world, &applied);
}

/// Before an unpaused step's battle work: the first step's tower buffs, then the component pass; once the match
/// has ended (its result decided, before the end timer runs out) the component is ended instead.
pub(super) fn before_update(world: &mut BattleWorld, tick: i32) {
    let ended = world.match_ended;
    let Some(augment) = world.augment.as_mut() else { return };
    if ended {
        augment.end();
        return;
    }
    let t = tick - augment.paused_steps();
    if tick == 0 {
        let percents = (augment.config().king_percent, augment.config().princess_percent);
        tower_buffs(world, percents);
    }
    let augment = world.augment.as_mut().expect("an augment");
    let applied = thrown(augment.step(t, &mut world.random));
    apply(world, &applied);
}

// Native 20261203-071751: the first step doubles each tower's hp and max (libg 0xffdde4).
fn tower_buffs(world: &mut BattleWorld, (king, princess): (i32, i32)) {
    let players = world.ladder.as_ref().expect("the match").player_count();
    for side in 0..players {
        let mut towers: Vec<_> = world.king_tower(side).into_iter().map(|t| (t, king)).collect();
        towers.extend(world.princess_towers(side).into_iter().map(|t| (t, princess)));
        for (tower, percent) in towers {
            if let Some(hp) = world.we_mut(tower).hit_points.as_mut() {
                if hp.hit_points != hp.maximum {
                    std::panic::panic_any(Refusal::new("an Augment tower buff on a damaged tower"));
                }
                hp.maximum = hp.maximum * percent / 100;
                hp.hit_points = hp.maximum;
            }
        }
    }
}

/// Each resolved augment swaps its side's deck card (`Applied::card`) for its NewSpell in place (libg 0x139770c).
fn apply(world: &mut BattleWorld, applied: &[Applied]) {
    for a in applied {
        let card = thrown(world.records().match_card(&a.new_spell));
        let side = world.ladder.as_mut().expect("the match").side_mut(a.side as i32);
        let mut deck = side.deck().to_vec();
        let Some(index) = deck.iter().position(|c| c.name == a.card) else {
            std::panic::panic_any(Refusal::new(format!("an augment of {}, which the deck no longer holds", a.card)));
        };
        if side.slot_flags(index as i32) != 0 {
            std::panic::panic_any(Refusal::new(format!("an augment of {}, an evolution or hero slot's card", a.card)));
        }
        deck[index] = (*card).clone();
        thrown(side.replace_deck(deck));
    }
}

impl PlayBook {
    /// An augmented play as it runs: `new_spell` from `old_spell`'s slot, at the item's cost.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_augmented_play<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        given: i32,
        (old_spell, new_spell, cost): (&str, &str, i32),
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
    ) {
        let family = world.augment.as_ref().map(|a| a.family(new_spell)).unwrap_or_default();
        if family.first() != Some(&old_spell) {
            std::panic::panic_any(Refusal::new(format!("{name} plays {new_spell}, which is no augment of {old_spell}")));
        }
        thrown(card_records::check_augment_play(world.records().tables(), new_spell));
        let card = thrown(world.records().card(new_spell));
        let own_cost = thrown(world.records().match_card(new_spell)).cost;
        if own_cost != cost {
            std::panic::panic_any(Refusal::new(format!(
                "diverged: {name} plays {new_spell} at cost {cost}, not its {own_cost}"
            )));
        }
        self.run_play(world, target, given, &card, level, side, x, y, name);
    }
}
