//! The deck order a battle deals from: forced cards first, then a seeded draw.

const WORDS: usize = 624;
const FIRST_DRAWS: usize = 4;

/// What the shuffle reads of a card.
pub trait Card {
    fn force_to_starting_hand(&self) -> bool;
    fn omit_from_starting_hand(&self) -> bool;

    /// An absent card: no place in the order.
    fn absent(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug)]
pub struct DeckShuffle {
    words: [i32; WORDS],
    index: usize,
}

impl DeckShuffle {
    fn new(seed: i32) -> Self {
        let mut words = [0; WORDS];
        words[0] = seed;
        for i in 1..WORDS {
            let previous = words[i - 1];
            let x = previous ^ (previous >> 30);
            words[i] = x.wrapping_mul(0x6c07_8965).wrapping_add(0x6c07_8965);
        }
        DeckShuffle { words, index: 0 }
    }

    // Gotcha: every `>>` is an arithmetic shift, not the Mersenne Twister's logical shift; kept as is.
    fn next(&mut self, bound: i32) -> i32 {
        if bound < 1 {
            return 0;
        }
        let words = &mut self.words;
        if self.index == 0 {
            for i in 0..WORDS {
                let next = words[if i == WORDS - 1 { 0 } else { i + 1 }];
                let far = words[if i < 227 { i + 397 } else { i - 227 }];
                let mut y = (words[i] & i32::MIN) | (next & 0x7fff_fffe);
                y = far ^ (y >> 1);
                words[i] = if (next & 1) != 0 { y ^ 0x9908_b0df_u32 as i32 } else { y };
            }
        }
        let mut y = words[self.index];
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680_u32 as i32;
        y ^= (y << 15) & 0xefc6_0000_u32 as i32;
        y ^= y >> 18;
        y &= 0x7fff_ffff;
        self.index = (self.index + 1) % WORDS;
        y % bound
    }

    /// The deck indices in the order they are dealt; an absent card is skipped.
    pub fn order<C: Card>(deck: &[C], seed: i32) -> Vec<i32> {
        let mut generator = DeckShuffle::new(seed);
        Self::deal(deck, |bound| generator.next(bound))
    }

    // Native-derived (native 20261130-022554).
    /// A Mirror-deck mode's order: `order` drawing the first card left each time, so a starting-hand
    /// flag still moves its card.
    pub fn in_order<C: Card>(deck: &[C]) -> Vec<i32> {
        Self::deal(deck, |_| 0)
    }

    fn deal<C: Card>(deck: &[C], mut pick: impl FnMut(i32) -> i32) -> Vec<i32> {
        let mut rest: Vec<i32> = (0..deck.len() as i32).filter(|&i| !deck[i as usize].absent()).collect();
        let mut order = Vec::new();
        let mut held = Vec::new();
        for k in (0..rest.len()).rev() {
            let card = &deck[rest[k] as usize];
            if card.force_to_starting_hand() {
                order.push(rest.remove(k));
            } else if card.omit_from_starting_hand() {
                held.push(rest.remove(k));
            }
        }
        while !rest.is_empty() && order.len() < FIRST_DRAWS {
            let at = pick(rest.len() as i32);
            order.push(rest.remove(at as usize));
        }
        for k in (0..held.len()).rev() {
            rest.push(held.remove(k));
        }
        while !rest.is_empty() {
            let at = pick(rest.len() as i32);
            order.push(rest.remove(at as usize));
        }
        order
    }
}
