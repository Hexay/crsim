//! LadderMatch's plays: the deck index a card is played from, the gates, and the item a deck card,
//! a Mirror or a variant card's play carries, with what each does to its side.

use crsim_tables::Refusal;

use crate::battle::data::failure::Built;
use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::hand::Hand;
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::r#match::match_side::MatchSide;
use crate::battle::r#match::mirror_item::MirrorItem;
use crate::battle::r#match::variant_item::VariantItem;
use crate::battle::unit::world_entity::team;

use super::{
    KING_DEAD, LEVEL_FIELD_BITS, LadderMatch, LadderWorld, MIRROR_EVO_LEVEL_OFFSET,
    NOT_ENOUGH_ELIXIR, NOT_IN_HAND, OVER, START_COOLDOWN, TOUCHDOWN_FROZEN,
};

fn refuse(message: String) -> ! {
    std::panic::panic_any(Refusal::new(message))
}

impl LadderMatch {
    /// The deck index a play of `card` runs from: a hand slot's first, else the deck's first.
    pub fn deck_index(&self, side: i32, card: &str) -> i32 {
        self.slot_index(side, &[card]).unwrap_or_else(|| refuse(format!("diverged: {card} is not in side {side}'s deck")))
    }

    /// The deck index of a card named in `cards`: a hand slot's first, else the deck's first.
    pub fn slot_index(&self, side: i32, cards: &[&str]) -> Option<i32> {
        let match_side = &self.sides[side as usize];
        let deck = match_side.deck();
        let held = |index: usize| cards.contains(&deck[index].name.as_str());
        let in_hand = match_side.hand.slots().into_iter().find(|&index| index != Hand::EMPTY && held(index as usize));
        in_hand.or_else(|| (0..deck.len()).find(|&index| held(index)).map(|index| index as i32))
    }

    /// `gate(side, index, cost, tick)`: 0 when the play may run, else the match's refusal code.
    /// The king is the player's team's pool.
    pub fn gate(w: &mut impl LadderWorld, side: i32, index: i32, cost: i32, tick: i32) -> i32 {
        if Self::decided(w) {
            return OVER;
        }
        if let Some(touchdown) = &w.ladder().touchdown {
            if touchdown.is_frozen() {
                return TOUCHDOWN_FROZEN;
            }
        } else {
            let king = Self::king(w, team(side));
            if w.hit_points(king).is_none_or(|hp| hp <= 0) {
                return KING_DEAD;
            }
        }
        let m = w.ladder();
        let match_side = &m.sides[side as usize];
        let slot = match_side.hand.slot_of(index);
        if !match_side.deck_hidden() && !(0..Hand::SLOTS).contains(&slot) {
            return NOT_IN_HAND;
        }
        if tick < m.start_cooldown_ticks {
            return START_COOLDOWN;
        }
        if match_side.whole_elixir() < cost {
            return NOT_ENOUGH_ELIXIR;
        }
        0
    }

    /// `gate(side, index, tick)`: a deck card's play, gated on the card's own cost.
    pub fn gate_card(w: &mut impl LadderWorld, side: i32, index: i32, tick: i32) -> i32 {
        let card = &w.ladder().sides[side as usize].deck()[index as usize];
        if card.mirror || card.variant.is_some() {
            panic!("{}'s play is gated on its item's cost", card.name);
        }
        let cost = card.cost;
        Self::gate(w, side, index, cost, tick)
    }

    pub fn mirror_item(w: &impl LadderWorld, side: i32, index: i32, level: i32) -> MirrorItem {
        let match_side = &w.ladder().sides[side as usize];
        let last = match_side.last_played_copy().cloned();
        let field = match_side.last_played_copy_field();
        let option = match_side.last_played_copy_option();
        Self::mirror_item_from(w, side, index, level, last.as_ref(), field, option)
    }

    pub fn mirror_item_of(
        w: &impl LadderWorld,
        side: i32,
        index: i32,
        level: i32,
        played: &EvolutionItem,
    ) -> MirrorItem {
        let card = w.ladder().sides[side as usize].deck()[played.index as usize].clone();
        if card.mirror || card.variant.is_some() {
            panic!("{} is the Mirror or a variant card, whose item is not a deck card's", card.name);
        }
        Self::mirror_item_from(w, side, index, level, Some(&card), played.field, -1)
    }

    fn mirror_item_from(
        w: &impl LadderWorld,
        side: i32,
        index: i32,
        level: i32,
        last: Option<&MatchCard>,
        field: i32,
        option: i32,
    ) -> MirrorItem {
        let m = w.ladder();
        let match_side = &m.sides[side as usize];
        let mirror = &match_side.deck()[index as usize];
        if !mirror.mirror {
            panic!("{} is not a Mirror", mirror.name);
        }
        let own = match_side.item(index);
        let mirror_level_field = level - 1;
        let Some(last) = last else {
            return MirrorItem {
                index,
                repeats: None,
                mirror_level_field,
                level_field: mirror_level_field,
                cost: mirror.cost,
                field: own.field,
                count: own.count,
            };
        };
        let evolved = last.form_row(MatchCard::EVO_FORM);
        let evolved_repeat = own.field == EvolutionItem::EVOLVED
            && !std::ptr::eq(evolved, last)
            && !m.excluded_evolutions[side as usize].contains(&evolved.name);
        if evolved_repeat && !last.mirror_uses_root_spell {
            refuse(format!(
                "an evolved Mirror of {}, a card with an evolved row whose row sets \
                 MirrorUsesRootSpell false, which no shipped row sets",
                last.name
            ));
        }
        let source = if evolved_repeat { evolved.clone() } else { repeated_card(last, field, option) };
        let offset = if evolved_repeat {
            w.records().global_number(MIRROR_EVO_LEVEL_OFFSET).unwrap_or_else(|e| panic!("{}", e.message()))
        } else {
            m.mirror_level_offset
        };
        let level_field = (mirror_level_field + offset).max(0);
        if level_field >= 1 << LEVEL_FIELD_BITS {
            panic!("a Mirror's level past its item's level field: {level_field}");
        }
        let cost = (mirror.cost + source.cost).min(m.max_mana);
        MirrorItem {
            index,
            repeats: Some(source),
            mirror_level_field,
            level_field,
            cost,
            field: own.field,
            count: own.count,
        }
    }

    pub fn pick_option(&self, side: i32, card: &str, promised: i32) -> i32 {
        let index = self.deck_index(side, card);
        let match_side = &self.sides[side as usize];
        let Some(variant) = &match_side.deck()[index as usize].variant else {
            panic!("{card} is not a variant card");
        };
        let free = match_side.elixir - promised * MatchSide::SCALE;
        variant.pick(free, self.timeline.full_bar_ms, self.max_mana)
    }

    pub fn variant_item(&self, side: i32, index: i32, option: i32) -> VariantItem {
        let card = &self.sides[side as usize].deck()[index as usize];
        let Some(variant) = &card.variant else {
            panic!("{} is not a variant card", card.name);
        };
        let picked = &variant.options[option as usize];
        VariantItem {
            index,
            option,
            spell: picked.spell.clone(),
            cost: picked.cost,
            elixir_production_stop_time_ms: picked.elixir_production_stop_time_ms,
        }
    }

    pub fn item(&self, side: i32, index: i32) -> EvolutionItem {
        self.sides[side as usize].item(index)
    }

    pub fn item_as(&self, side: i32, index: i32, field: i32) -> EvolutionItem {
        self.sides[side as usize].item_as(index, field)
    }

    pub fn play(&mut self, side: i32, index: i32) {
        self.sides[side as usize].play(index);
    }

    /// `play(side, EvolutionItem)`.
    pub fn play_item(&mut self, side: i32, item: &EvolutionItem) {
        self.sides[side as usize].play_item(item);
    }

    pub fn refused(&mut self, side: i32, item: &EvolutionItem) {
        self.sides[side as usize].refused(item);
    }

    pub fn placement_refused(&mut self, side: i32, item: &EvolutionItem) {
        self.sides[side as usize].placement_refused(item);
    }

    pub fn mirror_refused(&mut self, side: i32, item: &MirrorItem) {
        self.sides[side as usize].mirror_refused(item);
    }

    pub fn play_mirror(&mut self, side: i32, item: &MirrorItem) {
        if item.repeats.is_none() {
            panic!("a Mirror with nothing to repeat is not played");
        }
        self.sides[side as usize].play_mirror(item);
    }

    pub fn play_variant(&mut self, side: i32, item: &VariantItem) {
        self.sides[side as usize].play_variant(item);
    }

    /// `deckWith(side, indices, cards)`: the side's deck with cards dealt into those indices.
    pub fn deck_with(w: &impl LadderWorld, side: i32, indices: &[i32], cards: &[String]) -> Built<Vec<MatchCard>> {
        if indices.len() != cards.len() {
            panic!("one card for each deck index replaced");
        }
        let match_side = &w.ladder().sides[side as usize];
        let mut deck = match_side.deck().to_vec();
        let flags: Vec<i32> = (0..deck.len() as i32).map(|i| match_side.slot_flags(i)).collect();
        for (k, &index) in indices.iter().enumerate() {
            if index < 0 || index as usize >= deck.len() {
                panic!("no deck index {index}");
            }
            deck[index as usize] = (*w.records().match_card(&cards[k])?).clone();
        }
        Self::check_slots(side, &deck, &flags, w.records())?;
        Ok(deck)
    }
}

fn repeated_card(last: &MatchCard, field: i32, played: i32) -> MatchCard {
    if field == EvolutionItem::HERO {
        return last.form_row(MatchCard::HERO_FORM).clone();
    }
    if let Some(variant) = &last.variant {
        if last.mirror_uses_root_spell {
            refuse(format!(
                "a Mirror of the variant card {} as the card itself, whose row casts no option, \
                 which no row sets",
                last.name
            ));
        }
        if played < 0 {
            panic!("{} was played as no option", last.name);
        }
        let option = &variant.options[played as usize];
        return MatchCard::basic(
            option.spell.clone(),
            option.cost,
            false,
            false,
            option.elixir_production_stop_time_ms,
            false,
            None,
        );
    }
    if !last.mirror_uses_root_spell && field != 0 {
        refuse(format!(
            "a Mirror of the evolved play of {} as its evolved row, which no row sets",
            last.name
        ));
    }
    last.clone()
}
