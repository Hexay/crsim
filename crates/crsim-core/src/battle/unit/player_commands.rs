//! The player's commands on a Standard1v1Battle: card plays and ability uses given as a client
//! gives them, their gates, and the costs a side has promised.
//! Split: player_commands/give.rs holds the commands, player_commands/gates.rs the gates,
//! player_commands/codes.rs the refusal codes.

mod codes;
mod gates;
mod give;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::unit::standard1v1_battle::Standard1v1Battle;

pub const SCREEN: i32 = -1;
pub const NO_POINT: i32 = -1;
const DROP_WINDOW: i32 = 2;

/// Why a command was not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Refusal {
    #[default]
    None,
    MatchOver,
    KingDead,
    NotInHand,
    StartCooldown,
    CardPending,
    NotEnoughElixir,
    NoTile,
    NoChampion,
    Cooldown,
    NoCharges,
    NotChampion,
    AbilityPending,
    Clone,
    Frozen,
    AbilityDisabled,
    TouchdownFrozen,
}

/// The outcome of giving a command: its refusal or its ticks, cost and point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Giving {
    pub refusal: Refusal,
    pub code: i32,
    pub given_tick: i32,
    pub run_tick: i32,
    pub cost: i32,
    pub x: i32,
    pub y: i32,
}

impl Giving {
    pub fn without_point(refusal: Refusal, code: i32, given_tick: i32, run_tick: i32, cost: i32) -> Self {
        Giving { refusal, code, given_tick, run_tick, cost, x: NO_POINT, y: NO_POINT }
    }

    pub fn given(&self) -> bool {
        self.refusal == Refusal::None
    }
}

/// A command's kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Card,
    Mirror,
    Variant,
    Ability,
}

/// A given command awaiting its run tick.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Given {
    pub side: i32,
    pub kind: Kind,
    pub deck_index: i32,
    /// Shared, not copied, by forks.
    pub name: Arc<str>,
    pub run_tick: i32,
    pub expires_tick: i32,
    pub cost: i32,
    /// Where its play sits in the append-only `book.plays` once found (`standing` asks often).
    pub play: PlayHint,
}

/// A memo, not state: every hint equals every other, so two commands that differ only here are equal.
#[derive(Debug, Default)]
pub struct PlayHint(AtomicU32);

impl PlayHint {
    /// The index found last, if any (stored as index + 1, 0 for none).
    fn get(&self) -> Option<usize> {
        (self.0.load(Ordering::Relaxed) as usize).checked_sub(1)
    }

    fn set(&self, index: usize) {
        self.0.store(index as u32 + 1, Ordering::Relaxed);
    }
}

impl Clone for PlayHint {
    fn clone(&self) -> Self {
        PlayHint(AtomicU32::new(self.0.load(Ordering::Relaxed)))
    }
}

impl PartialEq for PlayHint {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for PlayHint {}

/// A promise's standing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Standing {
    #[default]
    Waiting,
    Kept,
    Dropping,
    Released,
}

/// A command's try; `kind` is None in a refused try.
#[derive(Clone, Debug)]
pub struct Tried {
    pub refused: Option<Giving>,
    pub deck_index: i32,
    pub kind: Option<Kind>,
    pub cost: i32,
    pub search_card: Option<Arc<DeployCard>>,
    pub option: i32,
    pub item_card: Option<Arc<DeployCard>>,
}

/// The battle is the `&mut Standard1v1Battle` each method takes.
#[derive(Clone, Debug, Default)]
pub struct PlayerCommands {
    pub given: Vec<Given>,
    /// Replayed Mirror plays whose command's fs gave another search card, item card or cost than the
    /// king's last card would (playback trusts the command's Mirror card).
    pub mirror_fs_moved: i32,
}

impl PlayerCommands {
    pub fn new(battle: &Standard1v1Battle) -> Self {
        if battle.world.ladder.is_none() {
            panic!("a player's commands are given in a match, which has hands");
        }
        PlayerCommands { given: Vec::new(), mirror_fs_moved: 0 }
    }
}
