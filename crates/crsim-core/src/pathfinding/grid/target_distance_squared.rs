//! Squared distance from a point to the target's own position (radius not subtracted).

pub trait TargetDistanceSquared {
    fn distance_squared(&self, x: i32, y: i32) -> i32;
}

impl<F: Fn(i32, i32) -> i32> TargetDistanceSquared for F {
    fn distance_squared(&self, x: i32, y: i32) -> i32 {
        self(x, y)
    }
}
