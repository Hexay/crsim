//! Context hit points, shields, heals, the level, and the tag word's fold and watches.
//! `shield_at`, `refresh_hit_points`, `begin_tick`, `name` and `side` are in world_entity.rs;
//! `WorldEntity::recompute_tags` is the bare fold, `recompute_tags` here the full one.

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_owner::name_of;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::pathfinding::combat::healing;
use crate::pathfinding::combat::hit_points::HitPoints;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::combat::rarity_table::RarityTable;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;

use super::{
    SIDE_BOTTOM, SIDE_TOP, WorldEntity, action_holder, action_tags, build_action, fold_layer, row_tags, team,
};

impl WorldEntity {
    /// `{hitpoints, shield}`.
    pub fn context_hitpoints(&self, level_index: i32) -> [i32; 2] {
        if level_index < 0 {
            crate::refuse!(
                "a context writer with no level, which reads {}'s hit points as they stand, is not modelled",
                self.name()
            );
        }
        let row = &self.data;
        let packed = packed_level::pack(
            (RarityTable::COMMON.relative_level << 8) | (level_index & 0xff),
            &row.rarity,
        );
        let hitpoints = level_scaling::hitpoints(
            &ScalingGlobals::standard(),
            row.hitpoints,
            packed,
            Some(&row.rarity),
            row.king,
            row.summoner_tower,
        );
        let shield = level_scaling::scale(
            &ScalingGlobals::standard(),
            row.shield_hitpoints,
            packed,
            ScalingMode::CardHitpoints,
            Some(&row.rarity),
        );
        [hitpoints, shield]
    }

    pub fn take_heal(&mut self, amount: i32, over_heal_percent: i32) {
        let king = self.data.king;
        if king && BattleWorld::PARTNER_SIDES.contains(&self.side()) {
            crate::refuse!(
                "a heal on the 2v2 partner king {}, which belongs on its team's pool (take_heal_in), \
                 is not routed there yet",
                self.name()
            );
        }
        let hp = self.hit_points.as_mut().expect("an entity with hit points");
        healing::heal(hp, amount, over_heal_percent, king);
        self.refresh_hit_points();
    }

    pub fn level(&self) -> i32 {
        packed_level::level(self.packed_level)
    }

    pub fn raise_capture_tags(&mut self, tags: i64) {
        self.view.pending_flags |= tags;
        self.capture_watched = true;
    }

    pub fn raise_watched(&mut self, tags: i64) {
        self.view.pending_flags |= tags;
        self.watch_tags();
    }

    pub fn watch_tags(&mut self) {
        self.tags_watched = true;
    }
}

// Native-derived.
/// `takeHeal` by handle: a 2v2 partner king's heal lands on its pool (`BattleWorld::pool_king`).
pub fn take_heal_in(w: &mut BattleWorld, me: EntityRef, amount: i32, over_heal_percent: i32) {
    let target = w.pool_king(me).unwrap_or(me);
    w.we_mut(target).take_heal(amount, over_heal_percent);
}

/// Over the hit points the caller holds.
pub(crate) fn shield_maximum_taken(hp: &HitPoints, row_shield: i32) -> i32 {
    if row_shield != 0 { row_shield } else { hp.shield_maximum }
}

pub fn shield_hit(w: &mut BattleWorld, me: EntityRef, damage: i32, shield_before: i32, cause: Option<EntityRef>) {
    let shield = w.we(me).hit_points.as_ref().expect("an entity with hit points").shield;
    if shield_before < 1 || damage < 1 || shield == shield_before {
        return;
    }
    let (tick, id) = (w.tick(), w.base_id(me));
    w.events.shield_hit(tick, id, damage, shield_before, shield);
    if shield == 0 {
        w.shield_broken_caused(me, cause);
    }
}

pub fn schedule_shield_lost(w: &mut BattleWorld, me: EntityRef, cause: Option<EntityRef>) {
    let Some(name) = w.we(me).data.shield_lost_action.clone() else {
        return;
    };
    let row = build_action(w, me, &name);
    let row_name = name_of(w, row);
    w.shield_lost_scheduled_caused(me, &row_name, cause);
    let holder = action_holder(w, me);
    let instigator = cause.map(|c| crate::battle::spawn::spawn_host::action_holder(w, c));
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, instigator);
}

/// `known`: `cause` is libg's hit source on this path, so None is its null (see DamageHost::taken_source).
pub fn schedule_damage_taken(w: &mut BattleWorld, me: EntityRef, cause: Option<EntityRef>, known: bool) {
    let Some(name) = w.we(me).data.on_damage_taken_action.clone() else {
        return;
    };
    let by_attacker = w.we(me).data.damage_taken_cause_is_attacker;
    // libg's runOwnAction with a null instigator schedules nothing (0x129e680).
    if by_attacker && cause.is_none() && known {
        return;
    }
    let row = build_action(w, me, &name);
    let holder = action_holder(w, me);
    let instigator = if by_attacker {
        let Some(cause) = cause else {
            crate::refuse!("{} takes a hit without an attacker, whose {name} cause is not established", w.we(me).name());
        };
        crate::battle::spawn::spawn_host::action_holder(w, cause)
    } else {
        holder
    };
    action_holder::schedule_caused(w, holder, row, OWN_DELAY, false, Some(instigator));
}

pub fn take_hit_point_share(w: &mut BattleWorld, me: EntityRef, from: EntityRef) {
    let old = w.we(from).hit_points.clone().expect("an entity with hit points");
    let e = w.we_mut(me);
    let hp = e.hit_points.as_mut().expect("an entity with hit points");
    let share = i64::from(old.hit_points) * i64::from(hp.maximum) / i64::from(old.maximum);
    hp.hit_points = share as i32;
    e.refresh_hit_points();
}

/// As the enemy team: 2v2 partners (sides 2, 3) face
/// their team's enemy, and neutral faces team 0 as before.
pub fn opposing(side: i32) -> i32 {
    if team(side) == SIDE_BOTTOM { SIDE_TOP } else { SIDE_BOTTOM }
}

pub fn launched(w: &mut BattleWorld, me: EntityRef, aim_x: i32, aim_y: i32) {
    match w.slot(me) {
        Slot::Character(_) => character_entity::launched(w, me, aim_x, aim_y),
        _ => launched_base(w, me, aim_x, aim_y),
    }
}

pub fn launched_base(_w: &mut BattleWorld, _me: EntityRef, _aim_x: i32, _aim_y: i32) {}

pub fn add_tag_fold(w: &mut BattleWorld, me: EntityRef) {
    recompute_tags(w, me);
}

/// The full word (action, buff and row tags).
pub fn recompute_tags(w: &mut BattleWorld, me: EntityRef) {
    let pending = w.we(me).view.pending_flags;
    let actions = action_tags(w, me);
    let buffs = w.we(me).buffs.tags();
    let row = row_tags(w, me);
    let view = &mut w.we_mut(me).view;
    view.flags = pending | actions | buffs | row;
    view.pending_flags = 0;
}

pub fn pre_hook(w: &mut BattleWorld, me: EntityRef) {
    match w.slot(me) {
        Slot::Character(_) => character_entity::pre_hook(w, me),
        _ => pre_hook_base(w, me),
    }
}

pub fn pre_hook_base(w: &mut BattleWorld, me: EntityRef) {
    recompute_tags(w, me);
    if w.we(me).tags_watched {
        let word = w.we(me).view.flags & watched_tag_mask(w);
        if word != w.we(me).watched_word {
            w.we_mut(me).watched_word = word;
            let (tick, id) = (w.tick(), w.base_id(me));
            w.events.tag_word_changed(tick, id, word);
        }
    }
    fold_layer(w, me);
    if w.we(me).capture_watched {
        let capture = w.capture_tags();
        let e = w.we(me);
        let word = e.view.flags & capture;
        let hidden = (e.view.flags & e.view.flag_bits.hidden()) != 0;
        if word != e.capture_word || hidden != e.capture_hidden {
            let e = w.we_mut(me);
            e.capture_word = word;
            e.capture_hidden = hidden;
            let (tick, id) = (w.tick(), w.base_id(me));
            w.events.capture_tags_folded(tick, id, hidden, word);
        }
    }
}

pub fn watched_tag_mask(w: &BattleWorld) -> i64 {
    let bits = &w.flag_bits;
    bits.no_move()
        | bits.no_move_allow_attract()
        | bits.no_attack()
        | bits.lock_target()
        | bits.force_is_air()
        | bits.disable_physical()
}
