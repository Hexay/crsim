//! A seat's fork: a deep copy without the enemy commands the seat cannot know of; and the
//! determinization of what it has not seen: the enemy's unseen cards shuffled or dealt anew, the
//! battle reseeded.

use std::collections::HashSet;

use crsim_core::battle::r#match::hand::Hand;
use crsim_core::battle::r#match::ladder_match::LadderMatch;

use super::LadderEnv;
use super::checks::bracket_ints;
use crate::fault::{built, core};
use crate::random::SplittableRandom;

impl LadderEnv {
    pub fn check_forkable(&self, seat: i32) -> Result<(), String> {
        if !(-1..=1).contains(&seat) {
            return Err(format!("a seat is 0 or 1, or -1 for none, got {seat}"));
        }
        if self.standard.is_none() || self.done || self.fault.is_some() {
            return Err("only a running episode is forked".to_owned());
        }
        Ok(())
    }

    /// `fork(seat)`: the caller copies the buffers this env last wrote along with it.
    pub fn fork(&self, seat: i32) -> Result<LadderEnv, String> {
        self.check_forkable(seat)?;
        let mut fork = self.clone();
        fork.withdraw_unknown(seat);
        Ok(fork)
    }

    /// `fork(seat)` on this env in place, for a caller that already owns a copy.
    pub fn fork_in_place(&mut self, seat: i32) -> Result<(), String> {
        self.check_forkable(seat)?;
        self.withdraw_unknown(seat);
        Ok(())
    }

    fn withdraw_unknown(&mut self, seat: i32) {
        if seat != -1 {
            self.withdraw_side(1 - seat);
        }
    }

    fn withdraw_side(&mut self, enemy: i32) {
        let standard = self.standard.as_mut().expect("a battle");
        for w in std::mem::take(&mut self.waiting) {
            if w.side == enemy {
                let commands = &mut self.commands;
                core(|| commands.withdraw(standard, &w.name));
                self.withdrawn += 1;
                self.given_cards.remove(&w.name);
            } else {
                self.waiting.push(w);
            }
        }
        for w in std::mem::take(&mut self.ability_waiting) {
            if w.side == enemy {
                let commands = &mut self.commands;
                core(|| commands.withdraw(standard, &w.name));
                self.withdrawn += 1;
            } else {
                self.ability_waiting.push(w);
            }
        }
    }

    pub fn shuffle_unseen_enemy_cards(&mut self, seat: i32, random: &mut SplittableRandom) {
        let enemy = 1 - seat;
        let deck = &self.decks[enemy as usize];
        let seen: HashSet<&String> = self.enemy_seen[seat as usize].iter().collect();
        let hand = &self.ladder().side(enemy).hand;
        let mut places = Vec::new();
        let mut cards = Vec::new();
        for (k, &card) in hand.slots().iter().enumerate() {
            if card != Hand::EMPTY && !seen.contains(&deck[card as usize]) {
                places.push(k as i32);
                cards.push(card);
            }
        }
        for (j, &card) in hand.queue().iter().enumerate() {
            if !seen.contains(&deck[card as usize]) {
                places.push(Hand::SLOTS + j as i32);
                cards.push(card);
            }
        }
        for i in (1..cards.len()).rev() {
            let k = random.next_int_below(i as i32 + 1) as usize;
            cards.swap(k, i);
        }
        let ladder = self.battle_mut().world.ladder.as_mut().expect("a match");
        ladder.side_mut(enemy).hand.rearrange(&places, &cards);
    }

    /// The slot flags of the enemy deck's places the seat has not seen played.
    pub fn enemy_unseen_slots(&self, seat: i32) -> Vec<i32> {
        let enemy = (1 - seat) as usize;
        self.unseen_enemy_places(seat).iter().map(|&i| self.slots[enemy][i]).collect()
    }

    /// The enemy deck's cards a determinization keeps: seen ones and queued-but-unshown ones. Deal pools exclude
    /// them, since a deck holds each card once.
    pub fn enemy_dealt(&self, seat: i32) -> Vec<String> {
        let deck = &self.decks[(1 - seat) as usize];
        let unseen = self.unseen_enemy_places(seat);
        (0..deck.len()).filter(|i| !unseen.contains(i)).map(|i| deck[i].clone()).collect()
    }

    /// A play is queued before the seat sees its card, and the battle refuses to re-deal a queued card.
    fn unseen_enemy_places(&self, seat: i32) -> Vec<usize> {
        let enemy = 1 - seat;
        let deck = &self.decks[enemy as usize];
        let seen = &self.enemy_seen[seat as usize];
        let battle = self.battle();
        (0..deck.len()).filter(|&i| !seen.contains(&deck[i]) && battle.redealable(enemy, i as i32)).collect()
    }

    pub fn deal_unseen_enemy_cards(
        &mut self,
        seat: i32,
        cards: &[String],
        card_slots: Option<&[i32]>,
        random: &mut SplittableRandom,
    ) -> Result<(), String> {
        let enemy = (1 - seat) as usize;
        let places = self.unseen_enemy_places(seat);
        if cards.len() != places.len() {
            return Err(format!(
                "the seat has not seen {} of the enemy's cards, and {} cards are given: [{}]",
                places.len(),
                cards.len(),
                cards.join(", ")
            ));
        }
        let vocabulary = &self.shared.vocabulary;
        let kept = self.enemy_dealt(seat);
        let mut given = HashSet::new();
        for card in cards {
            if !vocabulary.is_deck_card(card) {
                return Err(format!("the tables ({}) have no card named {card}", vocabulary.data_version()));
            }
            if kept.contains(card) {
                return Err(format!("{card} is a card the enemy deck keeps (seen or queued)"));
            }
            if !given.insert(card) {
                return Err(format!("a deck holds {card} twice: [{}]", cards.join(", ")));
            }
        }
        let flags: Vec<i32> = places.iter().map(|&i| self.slots[enemy][i]).collect();
        let dealt = match card_slots {
            None => self.deal_into_slots(&flags, cards, random)?,
            Some(card_slots) => deal_by_slots(&flags, cards, card_slots, random)?,
        };
        let placed: Vec<String> = dealt.iter().map(|&c| cards[c].clone()).collect();
        let indices: Vec<i32> = places.iter().map(|&i| i as i32).collect();
        let standard = self.battle_mut();
        core(|| standard.replace_unplayed_cards(enemy as i32, &indices, &placed));
        for (k, &place) in places.iter().enumerate() {
            self.decks[enemy][place] = placed[k].clone();
        }
        Ok(())
    }

    fn deal_into_slots(&self, flags: &[i32], cards: &[String], random: &mut SplittableRandom) -> Result<Vec<usize>, String> {
        let order = shuffled(cards.len(), random);
        let flagged: Vec<usize> = (0..flags.len()).filter(|&p| flags[p] != 0).collect();
        let mut dealt = vec![0; flags.len()];
        let mut used = vec![false; cards.len()];
        if !self.fill_slots(&flagged, 0, flags, cards, &order, &mut used, &mut dealt) {
            return Err(format!(
                "no deal of the cards [{}] puts a card each evolution or hero slot holds into the unseen places of \
                 slot flags {}",
                cards.join(", "),
                bracket_ints(flags)
            ));
        }
        let mut next = 0;
        for place in 0..flags.len() {
            if flags[place] == 0 {
                while used[order[next]] {
                    next += 1;
                }
                used[order[next]] = true;
                dealt[place] = order[next];
            }
        }
        Ok(dealt)
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_slots(
        &self,
        flagged: &[usize],
        k: usize,
        flags: &[i32],
        cards: &[String],
        order: &[usize],
        used: &mut [bool],
        dealt: &mut [usize],
    ) -> bool {
        if k == flagged.len() {
            return true;
        }
        let place = flagged[k];
        let records = self.battle().world.records();
        for &card in order {
            if !used[card] && core(|| built(LadderMatch::slot_holds(records, &cards[card], flags[place]))) {
                used[card] = true;
                dealt[place] = card;
                if self.fill_slots(flagged, k + 1, flags, cards, order, used, dealt) {
                    return true;
                }
                used[card] = false;
            }
        }
        false
    }

    pub fn reseed(&mut self, state: i32) {
        self.battle_mut().world.seed(state);
    }
}

fn deal_by_slots(
    flags: &[i32],
    cards: &[String],
    card_slots: &[i32],
    random: &mut SplittableRandom,
) -> Result<Vec<usize>, String> {
    let mut sorted_flags = flags.to_vec();
    sorted_flags.sort();
    let mut sorted_slots = card_slots.to_vec();
    sorted_slots.sort();
    if card_slots.len() != cards.len() || sorted_flags != sorted_slots {
        return Err(format!(
            "the unseen places hold the slot flags {}, the cards given {}",
            bracket_ints(&sorted_flags),
            bracket_ints(card_slots)
        ));
    }
    let mut dealt = vec![0; flags.len()];
    let order = shuffled(flags.len(), random);
    let mut taken = vec![false; flags.len()];
    for (card, &card_flags) in card_slots.iter().enumerate() {
        for &place in &order {
            if !taken[place] && flags[place] == card_flags {
                taken[place] = true;
                dealt[place] = card;
                break;
            }
        }
    }
    Ok(dealt)
}

fn shuffled(n: usize, random: &mut SplittableRandom) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        let k = random.next_int_below(i as i32 + 1) as usize;
        order.swap(k, i);
    }
    order
}
