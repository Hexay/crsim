//! A target resolver's Cone shape (a Circle with an angle): its direction and the test that keeps
//! an object inside it.

use serde::Serialize;

use crate::pathfinding::math::fixed_math;

const FULL_TURN: i32 = 359;
const REACH_LIMIT: i32 = 89;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "$class", rename = "ConeShape", rename_all = "camelCase")]
pub struct ConeShape {
    pub radius: i32,
    pub angle: i32,
    pub angle_offset: i32,
    pub use_direction: bool,
    pub check_origin: bool,
}

impl ConeShape {
    pub fn direction(&self, heading: i32) -> i32 {
        (self.angle_offset + if self.use_direction { heading } else { 0 }).rem_euclid(360)
    }

    pub fn keeps(&self, direction: i32, dx: i32, dy: i32, collision_radius: i32) -> bool {
        let half = self.angle / 2;
        // The squared distance in 32 bits, compared without sign, as the shape compares it.
        let squared = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy));
        if self.check_origin {
            if (squared as u32) > (self.radius.wrapping_mul(self.radius) as u32) {
                return false;
            }
            if self.angle > FULL_TURN || (dx | dy) == 0 {
                return true;
            }
            return off_axis(direction, dx, dy).wrapping_abs() <= half;
        }
        if self.angle > FULL_TURN {
            return true;
        }
        let past = off_axis(direction, dx, dy).wrapping_abs() - half;
        if past < 1
            || (squared as u32) <= (collision_radius.wrapping_mul(collision_radius) as u32)
        {
            return true;
        }
        if past > REACH_LIMIT {
            return false;
        }
        let across = i64::from(fixed_math::sine1024(past)) * i64::from(fixed_math::isqrt(squared));
        collision_radius >= (across / 1024) as i32
    }
}

fn off_axis(direction: i32, dx: i32, dy: i32) -> i32 {
    let turn = (fixed_math::angle_of_vector(dx, dy) - direction).rem_euclid(360);
    if turn > 179 { turn - 360 } else { turn }
}
