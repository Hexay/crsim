//! One circle or box query against the `SpatialIndex`: half height 0 is a circle test, a type mask
//! of 0 keeps every type, an exclude team of -1 keeps every team.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpatialQuery {
    pub x: i32,
    pub y: i32,
    /// A negative radius does not by itself empty the answer: only inverted bucket spans do.
    pub radius: i32,
    pub half_height: i32,
    pub kings_last: bool,
    pub building_aware: bool,
    pub type_mask: i32,
    pub exclude_team: i32,
}

impl SpatialQuery {
    /// The record's canonical constructor.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        x: i32,
        y: i32,
        radius: i32,
        half_height: i32,
        kings_last: bool,
        building_aware: bool,
        type_mask: i32,
        exclude_team: i32,
    ) -> Self {
        SpatialQuery {
            x,
            y,
            radius,
            half_height,
            kings_last,
            building_aware,
            type_mask,
            exclude_team,
        }
    }

    pub const fn target_candidates(x: i32, y: i32, radius: i32) -> Self {
        SpatialQuery::new(x, y, radius, 0, true, false, 0, -1)
    }

    pub const fn multi_target_candidates(x: i32, y: i32, radius: i32) -> Self {
        SpatialQuery::new(x, y, radius, 0, false, false, 0, -1)
    }
}
