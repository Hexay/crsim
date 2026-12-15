//! MatchSide's visit and elixir adds, the plays and refusals of each item kind, and the spend.

use super::MatchSide;
use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::r#match::mirror_item::MirrorItem;
use crate::battle::r#match::timeline::Timeline;
use crate::battle::r#match::variant_item::VariantItem;

impl MatchSide {
    /// One tick's visit: the hand's refill, the regeneration and the last play's copy; the slot
    /// refilled, or -1.
    pub fn visit(&mut self, timeline: &Timeline, max_mana: i32) -> i32 {
        let refilled = self.hand.refill(timeline.next_card_cooldown_ms);
        self.regenerate(timeline.full_bar_ms, max_mana);
        // Most ticks copy the same card again: skip the clone (and its allocations) then.
        if self.last_played_copy != self.last_played {
            self.last_played_copy.clone_from(&self.last_played);
        }
        self.last_played_copy_field = self.last_played_field;
        self.last_played_copy_option = self.last_played_option;
        refilled
    }

    fn regenerate(&mut self, full_bar_ms: i32, max_mana: i32) {
        if full_bar_ms == 0 {
            return;
        }
        if self.production_stop_ms >= 1 {
            self.production_stop_ms = self.production_stop_ms.max(50) - 50;
            return;
        }
        let step = max_mana * 500000 / full_bar_ms;
        if step < 1 {
            return;
        }
        self.add(step, max_mana);
    }

    /// Adds elixir held to the cap, counting what goes over as wasted; never below 0.
    pub fn add(&mut self, amount: i32, max_mana: i32) {
        let cap = max_mana * Self::SCALE;
        let over = self.elixir + amount - cap;
        if over >= 1 {
            self.wasted += over;
        }
        let total = self.elixir + amount;
        self.elixir = if total > 0 { total.min(cap) } else { 0 };
    }

    /// Plays the deck card as its item.
    pub fn play(&mut self, index: i32) {
        let item = self.item(index);
        self.play_item(&item);
    }

    pub fn play_item(&mut self, item: &EvolutionItem) {
        let index = item.index;
        self.play_paid(index, item.cost, item.spell.elixir_production_stop_time_ms);
        self.count_item(item);
        self.last_played = Some(self.deck[index as usize].clone());
        self.last_played_field = item.field;
        self.last_played_option = -1;
    }

    /// A play refused at its run still moves the count.
    pub fn refused(&mut self, item: &EvolutionItem) {
        self.count_item(item);
    }

    pub fn placement_refused(&mut self, item: &EvolutionItem) {
        if (self.slot_flags[item.index as usize] & Self::EVOLUTION_SLOT) != 0 {
            self.counts_unknown[item.index as usize] = true;
        }
    }

    fn count_item(&mut self, item: &EvolutionItem) {
        self.count(item.index, item.field);
    }

    fn count(&mut self, index: i32, field: i32) {
        let at = index as usize;
        if (self.slot_flags[at] & Self::EVOLUTION_SLOT) == 0 {
            return;
        }
        if field != 0 {
            self.evolution_counts[at] = 0;
        } else if self.evolution_counts[at]
            < self.deck[at].form_row(MatchCard::EVO_FORM).dark_elixir_cost
        {
            self.evolution_counts[at] += 1;
        }
    }

    pub fn play_variant(&mut self, item: &VariantItem) {
        self.play_paid(item.index, item.cost, item.elixir_production_stop_time_ms);
        self.last_played = Some(self.deck[item.index as usize].clone());
        self.last_played_field = 0;
        self.last_played_option = item.option;
    }

    /// A Mirror's play leaves the last card as it was.
    pub fn play_mirror(&mut self, item: &MirrorItem) {
        let stop = item
            .repeats
            .as_ref()
            .expect("a played Mirror repeats a card")
            .elixir_production_stop_time_ms;
        self.play_paid(item.index, item.cost, stop);
        self.count(item.index, item.field);
    }

    pub fn mirror_refused(&mut self, item: &MirrorItem) {
        if (self.slot_flags[item.index as usize] & Self::EVOLUTION_SLOT) != 0 {
            self.counts_unknown[item.index as usize] = true;
        }
    }

    fn play_paid(&mut self, index: i32, cost: i32, production_stop_time_ms: i32) {
        let spend = if cost > 0 { (cost * Self::SCALE).min(self.elixir) } else { 0 };
        self.spent += spend;
        self.elixir -= spend;
        if production_stop_time_ms >= 1 {
            self.production_stop_ms = production_stop_time_ms;
        }
        let slot = self.hand.slot_of(index);
        self.hand.remove_from_hand(slot);
        self.deploy_counter += 1;
    }

    /// Takes up to the amount from the elixir.
    pub fn spend(&mut self, amount: i32) {
        let spend = amount.min(self.elixir);
        self.spent += spend;
        self.elixir -= spend;
    }
}
