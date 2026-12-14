//! A character's card group chain as the group checks read it: whether it is chained, its members
//! from the first unit to the last, its team and its row's name.
use crate::battle::action::action_ref::ActionRef;
use crate::battle::data::failure::Failure;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupChain {
    pub grouped: bool,
    pub members: Vec<Member>,
    pub team: i32,
    pub row_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Member {
    /// `new EntityFilterSubject(member)`: the member itself.
    pub subject: EntityRef,
    /// The member's action holder (its owner).
    pub holder: EntityRef,
    pub is_self: bool,
    /// The entity the member rows are built for, bound to the built entity (see `member_actions`).
    pub actions: EntityRef,
}

/// built for the member and adopted.
pub fn member_actions(w: &mut BattleWorld, member: &Member, row: &str) -> ActionRef {
    let rows = w.actions.clone().expect("the battle's action rows");
    let built = rows
        .build(row, &w.binding(member.actions))
        .unwrap_or_else(|failure| match failure {
            Failure::Unsupported(refusal) => std::panic::panic_any(refusal),
            other => panic!("{other}"),
        });
    w.adopt(built)
}
