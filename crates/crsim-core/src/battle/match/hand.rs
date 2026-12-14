//! A side's hand: four slots of deck indices, the queue behind them and the refill cooldown.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hand {
    slots: [i32; Hand::SLOTS_USIZE],
    queue: Vec<i32>,
    pub cooldown_ms: i32,
}

impl Default for Hand {
    fn default() -> Self {
        Self::new()
    }
}

impl Hand {
    pub const SLOTS: i32 = 4;
    const SLOTS_USIZE: usize = Self::SLOTS as usize;
    pub const EMPTY: i32 = -1;

    pub fn new() -> Self {
        Hand {
            slots: [Self::EMPTY; Self::SLOTS_USIZE],
            queue: Vec::new(),
            cooldown_ms: 0,
        }
    }

    /// Queues the order and fills the slots from its front.
    pub fn deal(&mut self, order: &[i32]) {
        // native 061940: a deal of fewer than four cards leaves the other slots empty
        self.slots = [Self::EMPTY; Self::SLOTS_USIZE];
        self.queue.clear();
        self.queue.extend_from_slice(order);
        let count = (self.queue.len() as i32).min(Self::SLOTS);
        for k in 0..count {
            self.slots[k as usize] = self.queue.remove(0);
        }
    }

    pub fn slots(&self) -> [i32; Self::SLOTS_USIZE] {
        self.slots
    }

    pub fn queue(&self) -> &[i32] {
        &self.queue
    }

    /// The slot holding a deck index, or -1.
    pub fn slot_of(&self, index: i32) -> i32 {
        for k in 0..Self::SLOTS {
            if self.slots[k as usize] == index {
                return k;
            }
        }
        -1
    }

    /// Puts the given cards in the given places (slots 0-3, then the queue), which must already
    /// hold the same cards.
    pub fn rearrange(&mut self, places: &[i32], cards: &[i32]) {
        if places.len() != cards.len() {
            panic!("one card a place");
        }
        let mut now = vec![0; places.len()];
        for i in 0..places.len() {
            let place = places[i];
            if place < 0 || place as i64 >= i64::from(Self::SLOTS) + self.queue.len() as i64 {
                panic!("no place {place} in {self}");
            }
            now[i] = if place < Self::SLOTS {
                self.slots[place as usize]
            } else {
                self.queue[(place - Self::SLOTS) as usize]
            };
        }
        let mut given = cards.to_vec();
        now.sort();
        given.sort();
        if now != given {
            panic!("the places hold {now:?}, not {given:?}");
        }
        for i in 0..places.len() {
            if places[i] < Self::SLOTS {
                self.slots[places[i] as usize] = cards[i];
            } else {
                self.queue[(places[i] - Self::SLOTS) as usize] = cards[i];
            }
        }
    }

    /// Sets the slots, queue and cooldown from a checkpoint.
    pub fn restore(&mut self, slots: &[i32], queue: &[i32], cooldown_ms: i32) {
        if slots.len() != Self::SLOTS_USIZE {
            panic!("{} slots, not {}", Self::SLOTS, slots.len());
        }
        self.slots.copy_from_slice(slots);
        self.queue.clear();
        self.queue.extend_from_slice(queue);
        self.cooldown_ms = cooldown_ms;
    }

    /// Empties the slots and the queue; the cooldown stays.
    pub fn empty(&mut self) {
        self.slots.fill(Self::EMPTY);
        self.queue.clear();
    }

    /// Sends a slot's card to the back of the queue and empties the slot; the card, or EMPTY.
    pub fn remove_from_hand(&mut self, slot: i32) -> i32 {
        if !(0..Self::SLOTS).contains(&slot) || self.slots[slot as usize] == Self::EMPTY {
            return Self::EMPTY;
        }
        let card = self.slots[slot as usize];
        self.queue.push(card);
        self.slots[slot as usize] = Self::EMPTY;
        card
    }

    /// One visit's refill: once the cooldown has run out, the first empty slot takes the queue's
    /// front and the cooldown restarts; the slot refilled, or -1.
    pub fn refill(&mut self, next_card_cooldown_ms: i32) -> i32 {
        let left = self.cooldown_ms - 50;
        self.cooldown_ms = left.max(0);
        if left > 0 {
            return -1;
        }
        for k in 0..Self::SLOTS {
            if self.slots[k as usize] == Self::EMPTY {
                if !self.queue.is_empty() {
                    self.slots[k as usize] = self.queue.remove(0);
                }
                // The cooldown restarts even when the queue had nothing to give.
                self.cooldown_ms = next_card_cooldown_ms;
                return k;
            }
        }
        -1
    }
}

impl fmt::Display for Hand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {:?} cd {}", self.slots, self.queue, self.cooldown_ms)
    }
}
