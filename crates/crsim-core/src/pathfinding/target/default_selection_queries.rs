//! The game-mode answers the default target selection asks before it ranks anything.

use std::borrow::Cow;

use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefaultSelectionQueries {
    pub alternate_seed_active: bool,
    pub alternate_seed: Option<EntityRef>,
    pub suppress_tower_seed: bool,
    pub alternate_goal_mode: bool,
    pub special_objects_active: bool,
    pub special_objects: Vec<EntityRef>,
    pub registered_object_count: i32,
    pub plugin_override: bool,
    pub unit_side: i32,
    /// A `Cow` so the standard answers (every SelectionChain, placeholders too) allocate nothing.
    pub excluded_config_key: Option<Cow<'static, str>>,
}

impl DefaultSelectionQueries {
    /// `DefaultSelectionQueries.standard1v1()`.
    pub fn standard_1v1() -> Self {
        DefaultSelectionQueries {
            alternate_seed_active: false,
            alternate_seed: None,
            suppress_tower_seed: false,
            alternate_goal_mode: false,
            special_objects_active: false,
            special_objects: Vec::new(),
            registered_object_count: 4,
            plugin_override: false,
            unit_side: -1,
            excluded_config_key: Some(Cow::Borrowed("HeistStorage3")),
        }
    }

    pub fn expected_candidate_count(&self) -> i32 {
        self.registered_object_count / 2
    }
}
