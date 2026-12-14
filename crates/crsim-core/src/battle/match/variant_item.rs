//! The item a variant card's play carries: the option played, its spell, cost and production stop.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantItem {
    pub index: i32,
    pub option: i32,
    pub spell: String,
    pub cost: i32,
    pub elixir_production_stop_time_ms: i32,
}
