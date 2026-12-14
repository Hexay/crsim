//! Whether a targeting component may keep or take a target: ordered rules, the first refusal
//! ends the answer. Mode 1 keeps or takes, mode 0 re-checks; only the pending-damage rule reads it.

use super::target_view::{TargetView, TargetViews};
use super::targeting_config::TargetingConfig;
use super::targeting_state::TargetingState;
use super::validator_queries::ValidatorQueries;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::spatial_index::SpatialIndex;

pub const MODE_RECHECK: i32 = 0;
pub const MODE_TAKE: i32 = 1;
pub const TYPE_CHARACTER: i32 = 5;
pub const TYPE_CONTACT: i32 = 3;

const AVATARS_WITH_TOWER_SLOTS: i32 = 4;
const AVATARS_WITH_STRICT_TOWERS: i32 = 6;

pub fn validate(
    t: &TargetingState,
    target: Option<EntityRef>,
    mode: i32,
    w: &impl TargetViews,
    queries: &impl ValidatorQueries,
) -> bool {
    let cfg = &t.config;
    let only_buildings = cfg.target_only_buildings;
    // The configuration is asked before the hit list; the order is observable.
    if (cfg.special_range > 0 || cfg.dash_count > 0)
        && let Some(target) = target
        && t.hit_target_ids.contains(&w.grid(target).id)
    {
        return false;
    }
    if !t.alive_check_bypass {
        match target {
            Some(target) if w.grid(target).alive => {}
            _ => return false,
        }
    }
    shared_validate(
        t,
        target,
        false,
        only_buildings,
        false,
        (mode & 1) != 0,
        w,
        queries,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn shared_validate(
    t: &TargetingState,
    target: Option<EntityRef>,
    skip_team_check: bool,
    only_buildings: bool,
    acceptance_flag: bool,
    mode: bool,
    w: &impl TargetViews,
    queries: &impl ValidatorQueries,
) -> bool {
    let owner = t.owner;
    let Some(target) = target else {
        return false;
    };
    if target == owner {
        return false;
    }
    let entity = w.grid(target);
    let owner_entity = w.grid(owner);
    if !skip_team_check && SpatialIndex::team(w, target) == SpatialIndex::team(w, owner) {
        return false;
    }
    if (entity.flags & entity.flag_bits.untargetable()) != 0 {
        return false;
    }
    if queries.owner_ignores(entity.id) {
        return false;
    }

    let view = w.view(target);
    let cfg = &t.config;
    if owner_entity.entity_type == TYPE_CHARACTER {
        if entity.entity_type == TYPE_CONTACT
            && view.accepts_attacker(w, Some(owner), acceptance_flag)
        {
            return true;
        }
    } else {
        if owner_entity.entity_type == TYPE_CONTACT && !queries.non_character_owner_accepts(target)
        {
            return false;
        }
        return accepted(t, view, acceptance_flag, w);
    }

    let target_config = view.config.as_ref();
    if let Some(target_config) = target_config
        && let Some(key) = &target_config.config_key
        && Some(&**key) == queries.excluded_config_key()
    {
        return false;
    }
    if only_buildings {
        if cfg.target_only_buildings && !view.building(w) && !air_only_gate(cfg, view, w) {
            return false;
        }
        if !view.building(w) && !view.tower_flag(w) {
            if !view.presence_flag(w) {
                return false;
            }
            if !target_config.is_some_and(|c| c.building_target) {
                return false;
            }
        }
        if cfg.suck_elixir_speed >= 1 && !view.tower_flag(w) && !view.summoner_tower_column() {
            return false;
        }
    }
    if cfg.target_only_troops && view.building(w) {
        return false;
    }
    if cfg.do_not_target_towers && (view.summoner_tower_entity || view.tower_flag(w)) {
        return false;
    }
    if cfg.target_only_towers
        && !view.tower_flag(w)
        && !view.summoner_tower_entity
        && !air_only_gate(cfg, view, w)
    {
        return false;
    }
    if cfg.target_only_king_tower && !view.tower_flag(w) && !air_only_gate(cfg, view, w) {
        return false;
    }
    if view.air(w) && !cfg.attacks_air {
        return false;
    }
    if view.tower_flag(w) {
        if queries.avatar_count() == AVATARS_WITH_TOWER_SLOTS {
            if !view.alive(w) && queries.maps_to_tower_slot(target) {
                return false;
            }
        } else if queries.avatar_count() == AVATARS_WITH_STRICT_TOWERS && !view.alive(w) {
            return false;
        }
    }
    if view.ground(w) && !cfg.attacks_ground && cfg.attacks_air {
        return false;
    }
    if cfg.attack_sequence_mode != 0
        && view.presence_flag(w)
        && queries.attack_sequence_rejects(target)
    {
        return false;
    }
    if cfg.ignore_targets_with_buff
        && view.presence_flag(w)
        && !cfg.deprioritize_targets_with_buff
        && view.buff_component_present
        && queries.carries_ignored_buff(target)
    {
        return false;
    }
    if view.presence_flag(w) {
        if entity.state == 5 && !cfg.attacks_air {
            return false;
        }
        if entity.state == 7 {
            return false;
        }
    }
    if cfg.has_projectile && mode && !queries.unkillable(target) {
        return pending_damage_rule(t, view, queries, acceptance_flag, w);
    }
    accepted(t, view, acceptance_flag, w)
}

fn pending_damage_rule(
    t: &TargetingState,
    target: &TargetView,
    queries: &impl ValidatorQueries,
    acceptance_flag: bool,
    w: &impl TargetViews,
) -> bool {
    let amount = target.pending_damage_amount(w);
    let duration = target.pending_damage_duration(w);
    if amount == 0 {
        return accepted(t, target, acceptance_flag, w);
    }
    let hit_points_object = target.hit_points_present;
    let mut not_buffed = true;
    if target.buff_component_present {
        not_buffed = !queries.pending_damage_buff_holds(target.entity);
    }
    let mut recent = false;
    let mut keeps_attacker = false;
    let mut already_committed = false;
    if target.presence_flag(w) {
        let target_config = target.config.as_ref();
        keeps_attacker = target_config.is_some_and(|c| c.morph_keep_target);
        if target_config.is_some_and(|c| c.life_time >= 1) && !target.building(w) {
            keeps_attacker = true;
        }
        recent = queries.pending_damage_is_recent(target.entity, duration);
        already_committed =
            queries.committed_damage(target.entity, target.pending_damage_key) <= amount;
    }
    if !hit_points_object {
        return accepted(t, target, acceptance_flag, w);
    }
    if !queries.pending_damage_accepted(target.entity, amount) {
        return accepted(t, target, acceptance_flag, w);
    }
    if duration > t.globals.pending_damage_ignore_if_duration_less {
        return accepted(t, target, acceptance_flag, w);
    }
    let keep = recent || keeps_attacker || !(not_buffed || already_committed);
    if !keep {
        return false;
    }
    accepted(t, target, acceptance_flag, w)
}

fn accepted(
    t: &TargetingState,
    target: &TargetView,
    acceptance_flag: bool,
    w: &impl TargetViews,
) -> bool {
    target.hit_points_present && target.accepts_attacker(w, Some(t.owner), acceptance_flag)
}

pub(crate) fn air_only_gate(
    cfg: &TargetingConfig,
    target: &TargetView,
    w: &impl TargetViews,
) -> bool {
    if !cfg.attacks_air {
        return false;
    }
    if cfg.attacks_ground {
        return false;
    }
    if !target.presence_flag(w) {
        return false;
    }
    target.air(w)
}
