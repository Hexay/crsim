// Native-derived.
//! The Augment component (libg `AC`, battle+0x340): each wave of its WaveData opens on the battle tick
//! 20 x StartTimeS. That step draws the wave's offers before the battle's work, then pauses the battle. Paused
//! steps run commands and the offers' timers only; no object ticks and the clocks are held. Each offer resolves on
//! its timer's last step to the selected candidate (the first on a timeout or a bad index). The resolution swaps
//! the deck card's data OldSpell -> NewSpell in place.

pub mod config;
mod offer;

use config::AugmentConfig;

use crate::battle::battle_random::BattleRandom;
use crate::battle::data::failure::{Built, Failure};

/// One player's offers (libg AC +0x28.. per player).
#[derive(Clone, Debug, Default)]
pub struct Offers {
    /// AUGMENT row indices whose OldSpell the drafted deck holds, in table order.
    pub pool: Vec<usize>,
    pub candidates: Vec<usize>,
    pub active: Vec<usize>,
    pub shown: Vec<usize>,
    pub timer: i32,
    pub selected: i32,
    /// Skip (AC +0xb8/+0xc8/+0xd8): this offer may be skipped; a skip was used; the next offer grants every candidate.
    pub skip_offered: bool,
    pub skip_used: bool,
    pub grant_all: bool,
}

/// A resolved augment: the side and the AUGMENT row whose NewSpell replaces `card` in the deck: its OldSpell, or the
/// NewSpell of the active augment of that OldSpell it replaces (libg 0xff6ad8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub side: usize,
    pub card: String,
    pub new_spell: String,
}

#[derive(Clone, Debug)]
pub struct Augment {
    config: AugmentConfig,
    sides: Vec<Offers>,
    next_wave: usize,
    /// The rarity floor (AC +0x20), raised only with RarityFloorEnabled.
    floor: usize,
    pause: i32,
    paused_steps: i32,
}

impl Augment {
    /// The component at pick end: each side's pool from its drafted deck (libg 0xff9084).
    pub fn start(config: AugmentConfig, decks: &[Vec<String>]) -> Built<Self> {
        let mut sides = Vec::new();
        for deck in decks {
            let pool: Vec<usize> = (0..config.rows.len())
                .filter(|&i| config.rows[i].old_spell.as_ref().is_none_or(|old| deck.contains(old)))
                .collect();
            if pool.is_empty() {
                return Err(Failure::unsupported("an Augment pool left empty by the drafted deck"));
            }
            sides.push(Offers { pool, selected: -1, ..Offers::default() });
        }
        Ok(Augment { config, sides, next_wave: 0, floor: 0, pause: 0, paused_steps: 0 })
    }

    pub fn config(&self) -> &AugmentConfig {
        &self.config
    }

    pub fn paused(&self) -> bool {
        self.pause > 0
    }

    /// Steps the battle spent paused: battle time is the step count less these.
    pub fn paused_steps(&self) -> i32 {
        self.paused_steps
    }

    /// ct 163 (libg 0xff80ec): the side's selection; a later one overwrites it, and an offer opening resets it.
    pub fn select(&mut self, side: usize, index: i32) {
        self.sides[side].selected = index;
    }

    /// The battle's end (libg 0x1008f64 -> 0xff8e7c): no later wave opens; open offers close unresolved.
    pub fn end(&mut self) {
        self.next_wave = self.config.waves.len();
        for side in &mut self.sides {
            side.timer = 0;
        }
        self.pause = 0;
    }

    /// A paused step (STEP's early return): the pause counts down, then the timer pass.
    pub fn paused_step(&mut self) -> Built<Vec<Applied>> {
        self.pause -= 1;
        self.paused_steps += 1;
        self.timers()
    }

    /// An unpaused step's component pass at battle time `t`, before the battle's work: a wave opening on `t`
    /// draws its offers and starts the pause, then the timer pass.
    pub fn step(&mut self, t: i32, random: &mut BattleRandom) -> Built<Vec<Applied>> {
        if self.config.waves.get(self.next_wave).is_some_and(|w| w.start_ticks == t) {
            self.open_wave(random)?;
        }
        self.timers()
    }

    fn open_wave(&mut self, random: &mut BattleRandom) -> Built<()> {
        let wave = self.next_wave;
        self.pause = self.config.pause;
        let list = offer::rarities(&self.config, wave, &self.sides, &mut self.floor, random);
        for side in 0..self.sides.len() {
            if self.sides[side].timer >= 1 {
                return Err(Failure::unsupported("an Augment wave opening while a side's offer is open"));
            }
            let candidates = offer::candidates(&self.config, wave, &self.sides[side], &list, random);
            let offers = &mut self.sides[side];
            for &c in &candidates {
                if !offers.shown.contains(&c) {
                    offers.shown.push(c);
                }
            }
            // libg 0xff7adc: skippable on the first SkipSelectionMaxWaves waves, once, with a candidate to skip.
            offers.skip_offered =
                wave < self.config.draw.skip_waves && !offers.skip_used && !offers.grant_all && !candidates.is_empty();
            offers.candidates = candidates;
            offers.timer = self.config.timer;
            offers.selected = -1;
        }
        self.next_wave += 1;
        Ok(())
    }

    /// The timer pass: an offer whose timer runs out resolves and the pause turns to the after-pause.
    fn timers(&mut self) -> Built<Vec<Applied>> {
        let mut applied = Vec::new();
        for side in 0..self.sides.len() {
            let offers = &mut self.sides[side];
            if offers.timer <= 0 {
                continue;
            }
            offers.timer -= 1;
            if offers.timer > 0 {
                continue;
            }
            if offers.candidates.is_empty() {
                return Err(Failure::unsupported("an Augment offer with no candidate"));
            }
            let candidates = std::mem::take(&mut offers.candidates);
            let selected = std::mem::replace(&mut offers.selected, -1);
            let granted: Vec<usize> = if offers.grant_all {
                offers.grant_all = false;
                candidates
            } else if offers.skip_offered && usize::try_from(selected).ok() == Some(candidates.len()) {
                offers.skip_used = true;
                offers.grant_all = true;
                Vec::new()
            } else {
                let in_range = usize::try_from(selected).ok().filter(|&i| i < candidates.len());
                vec![candidates[in_range.unwrap_or(0)]]
            };
            self.sides[side].skip_offered = false;
            for aug in granted {
                applied.push(self.activate(side, aug)?);
            }
            self.pause = self.config.pause_after;
        }
        Ok(applied)
    }

    /// libg 0xff6ad8: the augment becomes active, replacing an active one of the same OldSpell, whose NewSpell is
    /// then the deck card it swaps.
    fn activate(&mut self, side: usize, aug: usize) -> Built<Applied> {
        let rows = &self.config.rows;
        let row = &rows[aug];
        let old_spell = row.old_spell.clone().ok_or_else(|| Failure::unsupported("an Augment with no OldSpell"))?;
        let active = &mut self.sides[side].active;
        let card = match active.iter().position(|&a| rows[a].old_spell == row.old_spell) {
            Some(i) => rows[active.remove(i)].new_spell.clone(),
            None => old_spell,
        };
        active.push(aug);
        Ok(Applied { side, card, new_spell: row.new_spell.clone() })
    }

    /// `card`'s family: its base card (the OldSpell of the AUGMENT row whose NewSpell it is, else itself) and every
    /// NewSpell of that base. A play runs from the slot holding any of them (`unit::...::augment::slot_of`).
    pub fn family<'a>(&'a self, card: &'a str) -> Vec<&'a str> {
        let rows = &self.config.rows;
        let base = rows.iter().find(|r| r.new_spell == card).and_then(|r| r.old_spell.as_deref()).unwrap_or(card);
        let swaps = rows.iter().filter(|r| r.old_spell.as_deref() == Some(base)).map(|r| r.new_spell.as_str());
        std::iter::once(base).chain(swaps).collect()
    }
}
