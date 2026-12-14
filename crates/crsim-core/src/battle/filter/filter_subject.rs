//! An object as a game object filter asks about it. Runtime half: `Subject`, the closed set of
//! implementors a census lists, see object_census.rs.

use std::collections::BTreeSet;

use crsim_tables::Refusal;

use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::kind_only_subject::KindOnlySubject;

/// One census entry: a WorldEntity, or a projectile/area effect known only by kind and team.
#[derive(Clone, Copy)]
pub enum Subject<'a> {
    Entity(EntityFilterSubject<'a>),
    Kind(KindOnlySubject),
}

macro_rules! delegate {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)*) => {
        $(fn $name(&self, $($arg: $ty),*) -> $ret {
            match self {
                Subject::Entity(s) => s.$name($($arg),*),
                Subject::Kind(s) => s.$name($($arg),*),
            }
        })*
    };
}

impl FilterSubject for Subject<'_> {
    delegate! {
        object_type() -> i32;
        team() -> i32;
        tags() -> i64;
        crown_tower() -> bool;
        building() -> bool;
        alive() -> bool;
        hidden() -> bool;
        underground() -> bool;
        summoner() -> bool;
        flying() -> bool;
        has_hit_points() -> bool;
        princess_tower() -> bool;
        is_clone() -> bool;
        attached_child() -> bool;
        row_name() -> &str;
        row_global_id() -> Result<i32, Refusal>;
        state() -> i32;
        dash_immune_ms() -> i32;
        dash_immunity_left_ms() -> i32;
        invisible_counter() -> i32;
        ignores_pushback() -> bool;
        kamikaze() -> bool;
        ignores_resurrect() -> bool;
        buffed_by(rows: &BTreeSet<String>, applier_id: i32) -> bool;
    }
}

pub const AREA_EFFECT: i32 = 3;
pub const PROJECTILE: i32 = 4;
/// A troop, a building or a tower.
pub const CHARACTER: i32 = 5;
pub const GOBLIN_REF: i32 = 6;

pub trait FilterSubject {
    fn object_type(&self) -> i32;

    /// The side's low bit.
    fn team(&self) -> i32;

    fn tags(&self) -> i64;

    fn crown_tower(&self) -> bool;

    fn building(&self) -> bool;

    fn alive(&self) -> bool;

    fn hidden(&self) -> bool;

    fn underground(&self) -> bool;

    /// The king tower.
    fn summoner(&self) -> bool;

    fn flying(&self) -> bool;

    fn has_hit_points(&self) -> bool;

    fn princess_tower(&self) -> bool;

    fn is_clone(&self) -> bool;

    fn attached_child(&self) -> bool;

    fn row_name(&self) -> &str;

    fn row_global_id(&self) -> Result<i32, Refusal> {
        Err(Refusal::new("the row of this object carries no global id"))
    }

    fn state(&self) -> i32;

    fn dash_immune_ms(&self) -> i32;

    /// The row's dash immunity time, held while dashing and counted down after; 0 for none.
    fn dash_immunity_left_ms(&self) -> i32;

    fn invisible_counter(&self) -> i32;

    fn ignores_pushback(&self) -> bool;

    fn kamikaze(&self) -> bool;

    fn ignores_resurrect(&self) -> bool;

    /// A buff of one of the rows whose source is the applier, or a projectile it launched.
    fn buffed_by(&self, rows: &BTreeSet<String>, applier_id: i32) -> bool {
        let _ = (rows, applier_id);
        false
    }
}
