//! A census subject that knows only its kind and team (a projectile or an area effect); every other
//! question is refused.

use crate::battle::filter::filter_subject::FilterSubject;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KindOnlySubject {
    pub kind: i32,
    pub team: i32,
}

impl KindOnlySubject {
    pub fn new(kind: i32, team: i32) -> Self {
        KindOnlySubject { kind, team }
    }

    fn unmodelled(&self) -> ! {
        crate::refuse!(
            "a filter that passes an object of kind {} asks more than it answers",
            self.kind
        )
    }
}

impl FilterSubject for KindOnlySubject {
    fn object_type(&self) -> i32 {
        self.kind
    }

    fn team(&self) -> i32 {
        self.team
    }

    fn tags(&self) -> i64 {
        self.unmodelled()
    }

    fn crown_tower(&self) -> bool {
        self.unmodelled()
    }

    fn building(&self) -> bool {
        self.unmodelled()
    }

    fn alive(&self) -> bool {
        self.unmodelled()
    }

    fn hidden(&self) -> bool {
        self.unmodelled()
    }

    fn underground(&self) -> bool {
        self.unmodelled()
    }

    fn summoner(&self) -> bool {
        self.unmodelled()
    }

    fn flying(&self) -> bool {
        self.unmodelled()
    }

    fn has_hit_points(&self) -> bool {
        self.unmodelled()
    }

    fn princess_tower(&self) -> bool {
        self.unmodelled()
    }

    fn is_clone(&self) -> bool {
        self.unmodelled()
    }

    fn attached_child(&self) -> bool {
        self.unmodelled()
    }

    fn row_name(&self) -> &str {
        self.unmodelled()
    }

    fn state(&self) -> i32 {
        self.unmodelled()
    }

    fn dash_immune_ms(&self) -> i32 {
        self.unmodelled()
    }

    fn dash_immunity_left_ms(&self) -> i32 {
        self.unmodelled()
    }

    fn invisible_counter(&self) -> i32 {
        self.unmodelled()
    }

    fn ignores_pushback(&self) -> bool {
        self.unmodelled()
    }

    fn kamikaze(&self) -> bool {
        self.unmodelled()
    }

    fn ignores_resurrect(&self) -> bool {
        self.unmodelled()
    }
}
