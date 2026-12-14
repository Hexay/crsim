//! ActionRows: the class builders setCharacterLevel through takenDamage,
//! the spawn cases and the damage types, split by what they build: `units.rs` (level, laser
//! ball, guard, ghost), `warps.rs` (Boss Bandit, warp), `resolvers.rs` (the target resolver
//! rows), `chains.rs` (the attack chains), `abilities.rs` (Mega Minion, target indicator, taunt,
//! ghost wait, counter), `spawns.rs`, `damage.rs` and `pull.rs` (client 17.456's pull rows).

mod abilities;
mod beams;
mod chains;
mod damage;
mod pull;
mod resolvers;
mod spawn_defaults;
mod spawn_reads;
mod spawned_binding;
mod spawns;
mod units;
mod warps;

/// A list as text: `[a, b]`.
fn listed(values: &[String]) -> String {
    format!("[{}]", values.join(", "))
}
