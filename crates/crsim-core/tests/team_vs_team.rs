//! 2v2 (TvT) core checks. Slice tests live in team_vs_team_{match,arena,replay}.rs.

use crsim_core::battle::unit::world_entity::team;

#[test]
fn team_is_the_side_in_1v1_and_neutral_is_team_2() {
    assert_eq!(team(0), 0);
    assert_eq!(team(1), 1);
    assert_eq!(team(2), 0);
    assert_eq!(team(3), 1);
    assert_eq!(team(100), 2);
}
