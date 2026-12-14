//! The two match-wide clone distances the speed budget reads while an entity is set up as a clone.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeedGlobals {
    pub clone_distance_x: i32,
    pub clone_distance_y: i32,
}

const STANDARD: SpeedGlobals = SpeedGlobals {
    clone_distance_x: 0,
    clone_distance_y: 250,
};

impl SpeedGlobals {
    pub const fn standard() -> Self {
        STANDARD
    }
}
