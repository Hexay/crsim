//! The options a variant card is played as, and which one a play picks.

use serde::Serialize;

use super::match_side::MatchSide;
use crate::battle::data::failure::{Built, check_argument};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "$class", rename = "SpellVariant", rename_all = "camelCase")]
pub struct SpellVariant {
    pub use_projected_time_summon: bool,
    pub options: Vec<SpellVariantOption>,
}

/// One option of a variant card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "$class", rename = "SpellVariant$Option", rename_all = "camelCase")]
pub struct SpellVariantOption {
    pub spell: String,
    pub trigger: i32,
    pub precast_pending_time_ms: i32,
    pub cost: i32,
    pub elixir_production_stop_time_ms: i32,
}

impl SpellVariant {
    pub fn new(use_projected_time_summon: bool, options: Vec<SpellVariantOption>) -> Built<Self> {
        check_argument(!options.is_empty(), || {
            "a variant card has an option to be played as".to_owned()
        })?;
        Ok(SpellVariant {
            use_projected_time_summon,
            options,
        })
    }

    /// The free elixir in hundredths: the elixir held to `MAX_MANA * 10000` and truncated, 0 at or
    /// below 0.
    pub fn free_hundredths(elixir: i32, max_mana: i32) -> i32 {
        if elixir <= 0 {
            return 0;
        }
        elixir.min(max_mana * MatchSide::SCALE) / 100
    }

    /// The option a play is picked as: the first whose trigger the free elixir reaches, else the
    /// last; its index.
    pub fn pick(&self, elixir: i32, full_bar_ms: i32, max_mana: i32) -> i32 {
        let free = Self::free_hundredths(elixir, max_mana) * 100;
        let ms_per_elixir = full_bar_ms / max_mana;
        let last = self.options.len() as i32 - 1;
        for i in 0..last {
            let option = &self.options[i as usize];
            let mut mana = free;
            if self.use_projected_time_summon && ms_per_elixir != 0 && option.precast_pending_time_ms >= 1
            {
                mana += option.precast_pending_time_ms / ms_per_elixir;
            }
            if mana >= option.trigger {
                return i;
            }
        }
        last
    }
}
