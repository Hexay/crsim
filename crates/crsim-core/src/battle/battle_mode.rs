//! The rules of the match around the entities. A closed set: the host answers `BattleHost` for
//! each, `Endless` with the trait defaults and `Ladder` from the world's LadderMatch.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleMode {
    /// `BattleMode.ENDLESS`: never over, ticks its entities every step.
    Endless,
    Ladder,
}
