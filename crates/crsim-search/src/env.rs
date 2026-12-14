//! What the search needs of a battle at a decision. crsim-env's battle implements it once it lands
//! (a `crsim-env` feature here); until then `GameEnv` over crsim-bot's `Game` does.

/// A battle at a decision. `Clone` is the fork: it must be cheap and fully independent.
pub trait SearchEnv: Clone + Send + Sync {
    /// The seat's schema-v4 mask (`actions::ENV_ACTIONS` bytes, 1 = open).
    fn mask(&self, seat: i32, out: &mut [u8]);

    /// The seat's schema-v4 observation (`actions::OBS_INTS` ints).
    fn observe(&self, seat: i32, out: &mut [i32]);

    /// Gives the seat's env action for this decision (0 waits). An action its mask closes is a bug of the caller.
    fn apply(&mut self, seat: i32, action: i32);

    /// Steps one decision (the env's decision ticks), or less when the match ends.
    fn step_decision(&mut self);

    /// +1 won / -1 lost / 0 draw from the seat's view once the match is decided, else None.
    fn terminal(&mut self, seat: i32) -> Option<f32>;

    /// Turns this fork into one determinization of what `seat` cannot know: the enemy's unseen cards dealt
    /// again and the battle's random source reseeded, both from `seed`.
    fn determinize(&mut self, seat: i32, seed: u64);

    /// A hand evaluation in [-1, 1] from the seat's view: the leaf value when no net gives one.
    fn fallback_value(&mut self, seat: i32) -> f32;

    /// The scripted rollout policy's env action for the seat at this decision.
    fn rollout_action(&mut self, seat: i32) -> i32;
}
