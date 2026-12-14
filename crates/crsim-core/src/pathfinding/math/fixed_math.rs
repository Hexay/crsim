//! Integer arithmetic shared by routing, movement and targeting. Division truncates toward zero
//! (`div`, `div_or_zero`); a shift is written as `>>` at the call site, never as a division.
//!
//! Overflow policy: only `s32` and the subtraction in `squared_distance` wrap on purpose, and
//! `div`/`modulo` wrap `MIN / -1` (to MIN and 0). Any other overflow panics under overflow-checks, so an input outside the ranges the
//! battle produces is loud rather than silently different.

use super::trig_tables;

pub const INT_MAX: i32 = i32::MAX;
/// The largest axis separation whose square fits in i32 (46340^2).
pub const GUARD_LIMIT: i32 = 46340;
pub const SATURATED_DISTANCE: i32 = 65535;

/// Panics on a zero divisor.
pub fn div(a: i32, b: i32) -> i32 {
    a.wrapping_div(b)
}

pub fn div_or_zero(a: i32, b: i32) -> i32 {
    if b == 0 { 0 } else { a.wrapping_div(b) }
}

/// Truncating remainder: the sign of `a`. Panics on a zero divisor.
pub fn modulo(a: i32, b: i32) -> i32 {
    a.wrapping_rem(b)
}

/// The low 32 bits of a wider value.
pub fn s32(value: i64) -> i32 {
    value as i32
}

/// Panics on a negative value.
pub fn isqrt(n: i32) -> i32 {
    assert!(n >= 0, "isqrt of a negative value: {n}");
    isqrt_long(i64::from(n)) as i32
}

/// Newton's iteration from the smallest power of two whose square is at least `n`.
pub fn isqrt_long(n: i64) -> i64 {
    assert!(n >= 0, "isqrt of a negative value: {n}");
    if n < 2 {
        return n;
    }
    let shift = (64 - (n - 1).leading_zeros() as i32 + 1) / 2;
    let mut root = 1i64 << shift;
    let mut next = (root + n / root) >> 1;
    while next < root {
        root = next;
        next = (root + n / root) >> 1;
    }
    root
}

/// `dx^2 + dy^2`, saturating at INT_MAX when an axis leaves ±46340 or the sum would not fit.
pub fn guarded_sum_of_squares(dx: i32, dy: i32) -> i32 {
    if !(-GUARD_LIMIT..=GUARD_LIMIT).contains(&dx) || !(-GUARD_LIMIT..=GUARD_LIMIT).contains(&dy) {
        return INT_MAX;
    }
    let a = dx * dx;
    let b = dy * dy;
    if b < INT_MAX - a { a + b } else { INT_MAX }
}

pub fn guarded_sum_of_squares3(dx: i32, dy: i32, dz: i32) -> i32 {
    if !(-GUARD_LIMIT..=GUARD_LIMIT).contains(&dz) {
        return INT_MAX;
    }
    let planar = guarded_sum_of_squares(dx, dy);
    if planar == INT_MAX {
        return INT_MAX;
    }
    let c = dz * dz;
    if c < INT_MAX - planar {
        planar + c
    } else {
        INT_MAX
    }
}

pub fn squared_distance(px: i32, py: i32, x: i32, y: i32) -> i32 {
    guarded_sum_of_squares(
        s32(i64::from(x) - i64::from(px)),
        s32(i64::from(y) - i64::from(py)),
    )
}

pub fn guarded_distance(dx: i32, dy: i32) -> i32 {
    let sum = guarded_sum_of_squares(dx, dy);
    if sum == INT_MAX {
        SATURATED_DISTANCE
    } else {
        isqrt(sum)
    }
}

/// Rescales `vector` in place to length about `scale`; answers its original length, and leaves
/// a zero vector untouched.
pub fn normalize(vector: &mut [i32; 2], scale: i32) -> i32 {
    let length = guarded_distance(vector[0], vector[1]);
    if length != 0 {
        vector[0] = div(vector[0] * scale, length);
        vector[1] = div(vector[1] * scale, length);
    }
    length
}

/// The larger absolute component plus 53/128 of the smaller.
pub fn approx_distance(dx: i32, dy: i32) -> i32 {
    let a = dx.wrapping_abs();
    let b = dy.wrapping_abs();
    let low = a.min(b);
    let high = a.max(b);
    high + ((low * 53) >> 7)
}

/// Sine of whole degrees scaled by 1024, any angle.
pub fn sine1024(degrees: i32) -> i32 {
    let angle = degrees.rem_euclid(360);
    let half_turn_angle = if angle >= 180 { angle - 180 } else { angle };
    let lookup_angle = half_turn_angle.min(180 - half_turn_angle);
    let value = trig_tables::sine(lookup_angle);
    if angle >= 180 { -value } else { value }
}

/// Rotates `vec` in place by whole degrees counter-clockwise, each component truncated toward 0.
pub fn rotate1024(vec: &mut [i32; 2], degrees: i32) {
    let c = sine1024(degrees + 90);
    let s = sine1024(degrees);
    let nx = c * vec[0] - s * vec[1];
    let ny = s * vec[0] + c * vec[1];
    vec[0] = (nx + if nx < 0 { 1023 } else { 0 }) >> 10;
    vec[1] = (ny + if ny < 0 { 1023 } else { 0 }) >> 10;
}

/// Heading in 0..359 degrees counter-clockwise from +x; the zero vector has heading 0.
pub fn angle_of_vector(x: i32, y: i32) -> i32 {
    if (x | y) == 0 {
        return 0;
    }
    if x >= 1 && y >= 0 {
        return if y < x {
            atan_ratio(y, x)
        } else {
            90 - atan_ratio(x, y)
        };
    }
    let ax = x.wrapping_abs();
    if x <= 0 && y >= 1 {
        return if ax < y {
            atan_ratio(ax, y) + 90
        } else {
            180 - atan_ratio(y, ax)
        };
    }
    let ay = y.wrapping_abs();
    if x < 0 && y <= 0 {
        if ay < ax {
            return atan_ratio(ay, ax) + 180;
        }
        return if y == 0 { 0 } else { 270 - atan_ratio(ax, ay) };
    }
    if ax < ay {
        return atan_ratio(ax, ay) + 270;
    }
    if x == 0 {
        return 0;
    }
    let degrees = atan_ratio(ay, ax);
    let wrapped = 360 - degrees;
    // A heading of a full turn is 0: callers unwrap around a parent's heading in 0..359.
    if wrapped == 360 {
        return 0;
    }
    if wrapped < 0 { wrapped + 360 } else { wrapped }
}

/// `numerator << 7` wraps in i32 on purpose (Rust `<<` checks only the shift amount).
fn atan_ratio(numerator: i32, denominator: i32) -> i32 {
    trig_tables::atan(div(numerator << 7, denominator))
}
