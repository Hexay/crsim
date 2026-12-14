//! The offsets of a card's units around its placement.

use crate::pathfinding::math::fixed_math;

#[allow(clippy::too_many_arguments)]
pub fn offset(
    mut index: i32,
    primary_count: i32,
    mut radius: i32,
    width: i32,
    side_flag: i32,
    lane_selector: i32,
    mut angle_shift: i32,
    secondary_count: i32,
    allow_reflection: bool,
    lane_sequence: bool,
) -> Vec<i32> {
    let mut slots =
        if secondary_count > 0 { 2 * primary_count.max(secondary_count) } else { primary_count };
    let special_pair = width != 0 && secondary_count == 1;
    if slots == 1 {
        return vec![0, 0];
    }
    let mut reflect;
    if slots == 7 {
        if index == 0 {
            return vec![0, 0];
        }
        index -= 1;
        slots = 6;
        reflect = false;
    } else {
        let reflected_lane = if slots == 2 || slots == 3 { 1 } else { 2 };
        reflect = lane_selector == reflected_lane && lane_sequence;
        angle_shift += match slots {
            2 => 90,
            3 => 180,
            4 => 45,
            5 => 180,
            _ => 0,
        };
    }
    if slots >= 3 && width == 0 {
        let sine = fixed_math::sine1024(div(90, primary_count));
        let denominator = div(sine * 1000, 1024);
        radius = div(radius * 577, denominator);
    }
    if slots >= 7 {
        let step = (3 * index) % 7;
        radius = div(radius * step, 6);
    }
    if special_pair {
        if index == 0 {
            return vec![0, 0];
        }
        return vec![
            if reflect { -width } else { width },
            if (side_flag & 1) != 0 { -radius } else { radius },
        ];
    }
    let x_angle;
    let y_angle;
    let y_divisor;
    if secondary_count == 0 {
        let angle = div(360 * index, slots) + angle_shift;
        x_angle = angle + 180;
        y_angle = angle + 90;
        y_divisor = 1024;
    } else {
        let mut secondary_phase = div(div(360, slots), 2);
        let mut primary_phase = secondary_phase;
        if primary_count < secondary_count {
            primary_phase += (180 / secondary_count) / 2;
        } else if secondary_count < primary_count {
            secondary_phase += (180 / primary_count) / 2;
        }
        let mut shift = if primary_count == 1 { 0 } else { angle_shift };
        if primary_count == 1 && index == 0 {
            primary_phase = 90;
        }
        if primary_count >= 2 && secondary_count == 1 {
            if index < primary_count {
                primary_phase = 90 / primary_count;
            }
            shift = 0;
        }
        let secondary_angle =
            secondary_phase + shift + div(360 * (index - primary_count), slots);
        let primary_angle = primary_phase + shift + div(360 * index, slots);
        if index >= primary_count {
            x_angle = secondary_angle + 270;
            y_angle = secondary_angle + 180;
        } else {
            x_angle = primary_angle + 90;
            y_angle = primary_angle;
        }
        y_divisor = -1024;
    }
    let mut x = div(fixed_math::sine1024(x_angle) * radius, 1024);
    let mut y = div(fixed_math::sine1024(y_angle) * radius, y_divisor);
    if width != 0 {
        x = div(index * width, slots - 1) - div(width, 2);
        y = radius * (index % 2) - div(radius, 2);
        if (side_flag & 1) != 0 {
            x = -x;
            y = -y;
            reflect = lane_selector == 1;
        }
    } else if (side_flag & 1) != 0 {
        y = -y;
    }
    if reflect && allow_reflection {
        x = -x;
    }
    vec![x, y]
}

pub fn div(a: i32, b: i32) -> i32 {
    if b == 0 { 0 } else { a / b }
}
