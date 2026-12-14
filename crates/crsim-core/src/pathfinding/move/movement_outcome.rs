//! What one displacement left behind: the entity's position and whether it reached its waypoint.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementOutcome {
    pub x: i32,
    pub y: i32,
    pub reached: i32,
}
