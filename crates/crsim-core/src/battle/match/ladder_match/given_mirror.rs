//! A Mirror's item when its play names the card it repeats: client 17.456's playback plays the
//! command's `fs` as it is (libg 0x11673dc, LogicSpellData vt+0x208), not the side's last card.

use crsim_tables::Refusal;

use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::r#match::mirror_item::MirrorItem;
use crate::battle::unit::world_entity::thrown;

use super::{LEVEL_FIELD_BITS, LadderMatch, LadderWorld};

fn refuse(message: String) -> ! {
    std::panic::panic_any(Refusal::new(message))
}

impl LadderMatch {
    /// `built` repeating the card `fs` names; `built` itself when it already repeats that card.
    pub fn mirror_item_repeating(w: &impl LadderWorld, side: i32, built: MirrorItem, fs: &str) -> MirrorItem {
        if built.repeats.as_ref().is_some_and(|card| card.name == fs) {
            return built;
        }
        if built.field == EvolutionItem::EVOLVED {
            refuse(format!(
                "an evolved Mirror whose fs names {fs}, not the card the simulator repeats: which \
                 level offset the client gives it is in no recording"
            ));
        }
        let source = (*thrown(w.records().match_card(fs))).clone();
        if source.mirror || source.variant.is_some() || source.form != MatchCard::BASIC_FORM {
            refuse(format!(
                "a Mirror whose fs names {fs}, a Mirror, variant card or card form other than the one \
                 the simulator repeats, which no recording plays"
            ));
        }
        let m = w.ladder();
        let mirror = &m.sides[side as usize].deck()[built.index as usize];
        let level_field = (built.mirror_level_field + m.mirror_level_offset).max(0);
        if level_field >= 1 << LEVEL_FIELD_BITS {
            panic!("a Mirror's level past its item's level field: {level_field}");
        }
        let cost = (mirror.cost + source.cost).min(m.max_mana);
        MirrorItem { repeats: Some(source), level_field, cost, ..built }
    }
}
