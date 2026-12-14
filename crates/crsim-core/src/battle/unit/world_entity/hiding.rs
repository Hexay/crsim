//! The hooks CharacterEntity overrides (hiding, tunnelling, the cast and the resume) and the untouchable tests (split from damage_queries.rs).

use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::pathfinding::grid_entities::EntityRef;

/// A WorldEntity hook CharacterEntity overrides: the dispatch and the base answer.
macro_rules! dispatch {
    ($name:ident, $base:ident, $method:literal, $line:literal, $world:ty $(, $ret:ty)?; |$w:ident, $me:ident| $body:block) => {
        #[doc = concat!("WorldEntity.", $method, " (dispatch; CharacterEntity overrides)")]
        pub fn $name(w: $world, me: EntityRef) $(-> $ret)? {
            match w.slot(me) {
                Slot::Character(_) => character_entity::$name(w, me),
                _ => $base(w, me),
            }
        }

        #[doc = concat!("WorldEntity.", $method, " (base answer)")]
        pub fn $base($w: $world, $me: EntityRef) $(-> $ret)? $body
    };
}

dispatch!(targeting_switched_off, targeting_switched_off_base, "targetingSwitchedOff", "1367", &mut BattleWorld; |_w, _me| {});
dispatch!(hidden, hidden_base, "hidden", "1373", &BattleWorld, bool; |_w, _me| { false });
dispatch!(tunnelling, tunnelling_base, "tunnelling", "1387", &BattleWorld, bool; |_w, _me| { false });
dispatch!(underground, underground_base, "underground", "1395", &BattleWorld, bool; |_w, _me| { false });
dispatch!(reachable_while_hidden, reachable_while_hidden_base, "reachableWhileHidden", "1439", &BattleWorld, bool; |_w, _me| { false });
dispatch!(keeps_target_while_casting, keeps_target_while_casting_base, "keepsTargetWhileCasting", "1444", &mut BattleWorld, bool; |_w, _me| { false });
dispatch!(resume_after_drop, resume_after_drop_base, "resumeAfterDrop", "1452", &mut BattleWorld; |w, me| {
    crate::refuse!("{} asked to resume, which only a dasher does", w.we(me).name());
});

pub fn unkillable(w: &BattleWorld, me: EntityRef) -> bool {
    let view = &w.we(me).view;
    (view.flags & view.flag_bits.unkillable()) != 0
}

pub fn passed_by(w: &BattleWorld, me: EntityRef, reaches_hidden: bool) -> bool {
    if !hidden(w, me) {
        return false;
    }
    if reaches_hidden {
        if !reachable_while_hidden(w, me) {
            crate::refuse!(
                "an area effect that reaches hidden units reaches {}, which is not modelled",
                w.we(me).name()
            );
        }
        return false;
    }
    true
}

pub fn passed_by_area_collection(w: &BattleWorld, me: EntityRef) -> bool {
    passed_by(w, me, false) || untouchable_dash(w, me, true)
}

pub fn untouchable(w: &BattleWorld, me: EntityRef) -> bool {
    untouchable_dash(w, me, true)
}

pub fn untouchable_dash(w: &BattleWorld, me: EntityRef, dash_immunity: bool) -> bool {
    match w.slot(me) {
        Slot::Character(_) => character_entity::untouchable_dash(w, me, dash_immunity),
        _ => untouchable_dash_base(w, me, dash_immunity),
    }
}

pub fn untouchable_dash_base(_w: &BattleWorld, _me: EntityRef, _dash_immunity: bool) -> bool {
    false
}
