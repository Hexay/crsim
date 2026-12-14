//! A command stamped with the tick it is due on. Its body is the action `C` the battle's host
//! runs; `id` is the command's identity (`unqueue` removes by it).

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleCommand<C> {
    pub id: u64,
    pub tick: i32,
    pub action: C,
}
