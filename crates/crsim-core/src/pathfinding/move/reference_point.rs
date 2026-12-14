//! The position of the entity a moving unit heads for, in game units.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReferencePoint {
    pub x: i32,
    pub y: i32,
}
