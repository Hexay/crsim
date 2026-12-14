//! The tick stamp, a refused try and the gate codes as refusals.

use crate::battle::r#match::ladder_match;
use crate::battle::unit::ability_command;

use super::{Giving, Refusal, Tried};

pub(super) fn stamp(tick: i32) -> i32 {
    tick.max(1)
}

pub(super) fn refused(refusal: Refusal, code: i32, given_tick: i32, run_tick: i32, cost: i32) -> Tried {
    Tried {
        refused: Some(Giving::without_point(refusal, code, given_tick, run_tick, cost)),
        deck_index: -1,
        kind: None,
        cost,
        search_card: None,
        option: -1,
        item_card: None,
    }
}

pub(super) fn play_refusal(code: i32) -> Refusal {
    match code {
        ladder_match::OVER => Refusal::MatchOver,
        ladder_match::KING_DEAD => Refusal::KingDead,
        ladder_match::NOT_IN_HAND => Refusal::NotInHand,
        ladder_match::START_COOLDOWN => Refusal::StartCooldown,
        ladder_match::NOT_ENOUGH_ELIXIR => Refusal::NotEnoughElixir,
        ladder_match::TOUCHDOWN_FROZEN => Refusal::TouchdownFrozen,
        _ => panic!("a match gate's code {code}"),
    }
}

pub(super) fn ability_refusal(code: i32) -> Refusal {
    match code {
        ability_command::KING_GONE => Refusal::KingDead,
        ability_command::NO_CHAMPION => Refusal::NoChampion,
        ability_command::COOLDOWN => Refusal::Cooldown,
        ability_command::NO_CHARGES => Refusal::NoCharges,
        ability_command::NOT_CHAMPION => Refusal::NotChampion,
        ability_command::PENDING => Refusal::AbilityPending,
        ability_command::CLONE => Refusal::Clone,
        ability_command::FROZEN => Refusal::Frozen,
        ability_command::DISABLED => Refusal::AbilityDisabled,
        ability_command::ELIXIR => Refusal::NotEnoughElixir,
        _ => panic!("an ability gate's code {code}"),
    }
}
