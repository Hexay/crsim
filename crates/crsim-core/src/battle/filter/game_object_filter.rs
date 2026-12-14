//! One game object filter row: whether an object passes it, for a team and a name.

use std::collections::BTreeSet;

use crsim_tables::Refusal;
use serde::{Serialize, Serializer};

use super::filter_subject::{self as subject, FilterSubject};
use crate::pathfinding::grid_entity_state as grid_state;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "GameObjectFilter", rename_all = "camelCase")]
pub struct GameObjectFilter {
    pub match_team_own: bool,
    pub match_team_enemy: bool,
    pub match_type_characters: bool,
    pub match_type_buildings: bool,
    pub match_type_projectiles: bool,
    pub match_type_aoe: bool,
    pub match_type_goblin_ref: bool,
    pub match_towers: bool,
    pub filter_hidden: bool,
    pub filter_invisible: bool,
    pub filter_underground: bool,
    pub filter_buildings: bool,
    pub filter_towers: bool,
    pub filter_summoner: bool,
    pub filter_flying: bool,
    pub filter_jumping: bool,
    pub filter_dash_immune: bool,
    pub filter_dragging: bool,
    pub filter_cloning: bool,
    pub filter_if_no_hitpoint_component: bool,
    pub filter_pushback_ignore: bool,
    pub match_attached_children: bool,
    pub filter_same_objects: bool,
    pub filter_tags: i64,
    pub filter_princess_towers: bool,
    pub filter_dead: bool,
    /// On unless the row writes it off: the 16.635.1 loader's default.
    pub respect_dodging_damage_cooldown: bool,
    pub filter_clones: bool,
    pub match_self: bool,
    pub filter_self: bool,
    pub filter_kamikaze: bool,
    pub filter_ignore_resurrect: bool,
    #[serde(serialize_with = "json_text_sorted")]
    pub include_characters_with_data: BTreeSet<String>,
    #[serde(serialize_with = "json_text_sorted")]
    pub exclude_characters_with_data: BTreeSet<String>,
    /// FilterIfNotBuffedByChecker (17.456: FilterIfNotBuffed with [CreatedByChecker]); empty for no such test.
    #[serde(serialize_with = "json_text_sorted")]
    pub require_buffs_from_asker: BTreeSet<String>,
    /// FilterIfBuffedByChecker; empty for no such test.
    #[serde(serialize_with = "json_text_sorted")]
    pub refuse_buffs_from_asker: BTreeSet<String>,
}

#[cfg(test)]
mod tests;

/// Every column off but `filter_dead` and `respect_dodging_damage_cooldown`.
impl Default for GameObjectFilter {
    fn default() -> Self {
        GameObjectFilter {
            match_team_own: false,
            match_team_enemy: false,
            match_type_characters: false,
            match_type_buildings: false,
            match_type_projectiles: false,
            match_type_aoe: false,
            match_type_goblin_ref: false,
            match_towers: false,
            filter_hidden: false,
            filter_invisible: false,
            filter_underground: false,
            filter_buildings: false,
            filter_towers: false,
            filter_summoner: false,
            filter_flying: false,
            filter_jumping: false,
            filter_dash_immune: false,
            filter_dragging: false,
            filter_cloning: false,
            filter_if_no_hitpoint_component: false,
            filter_pushback_ignore: false,
            match_attached_children: false,
            filter_same_objects: false,
            filter_tags: 0,
            filter_princess_towers: false,
            filter_dead: true,
            respect_dodging_damage_cooldown: true,
            filter_clones: false,
            match_self: false,
            filter_self: false,
            filter_kamikaze: false,
            filter_ignore_resurrect: false,
            include_characters_with_data: BTreeSet::new(),
            exclude_characters_with_data: BTreeSet::new(),
            require_buffs_from_asker: BTreeSet::new(),
            refuse_buffs_from_asker: BTreeSet::new(),
        }
    }
}

/// The census's form of a set: an array sorted by each element's JSON text.
fn json_text_sorted<S: Serializer>(set: &BTreeSet<String>, s: S) -> Result<S::Ok, S::Error> {
    let mut items: Vec<&String> = set.iter().collect();
    items.sort_by_cached_key(|v| serde_json::to_string(v).unwrap_or_default());
    s.collect_seq(items)
}

impl GameObjectFilter {
    /// Whether an object passes the filter, asked without an asker.
    pub fn matches<S: FilterSubject + ?Sized>(
        &self,
        object: &S,
        team: i32,
        name: &str,
    ) -> Result<bool, Refusal> {
        if self.match_self {
            return Err(Refusal::new(
                "a game object filter that sets MatchSelf is asked without its asker, which is not \
                 modelled",
            ));
        }
        if self.filter_self {
            return Err(Refusal::new(
                "a game object filter that lists the kind Self is asked without its asker, which \
                 is not modelled",
            ));
        }
        self.refuse_checkers_without_asker()?;
        Ok(self.passes(object, team, name))
    }

    fn refuse_checkers_without_asker(&self) -> Result<(), Refusal> {
        if !self.require_buffs_from_asker.is_empty() || !self.refuse_buffs_from_asker.is_empty() {
            return Err(Refusal::new(
                "a game object filter with a buff checker is asked without its asker, which is not \
                 modelled",
            ));
        }
        Ok(())
    }

    /// `asker` is true when the object is the asker.
    pub fn matches_by_asker<S: FilterSubject + ?Sized>(
        &self,
        object: &S,
        team: i32,
        name: &str,
        asker: bool,
    ) -> Result<bool, Refusal> {
        if self.match_self && !asker || self.filter_self && asker {
            return Ok(false);
        }
        self.refuse_checkers_without_asker()?;
        Ok(self.passes(object, team, name))
    }

    /// The asker-id form the buff checkers compare.
    pub fn matches_by_asker_id<S: FilterSubject + ?Sized>(
        &self,
        object: &S,
        team: i32,
        name: &str,
        asker: bool,
        asker_id: i32,
    ) -> bool {
        if self.match_self && !asker || self.filter_self && asker {
            return false;
        }
        if !self.passes(object, team, name) {
            return false;
        }
        if !self.require_buffs_from_asker.is_empty()
            && !object.buffed_by(&self.require_buffs_from_asker, asker_id)
        {
            return false;
        }
        self.refuse_buffs_from_asker.is_empty()
            || !object.buffed_by(&self.refuse_buffs_from_asker, asker_id)
    }

    fn dodging_damage<S: FilterSubject + ?Sized>(&self, object: &S, state: i32) -> bool {
        state == grid_state::DASHING && object.dash_immune_ms() > 0
            || self.respect_dodging_damage_cooldown && object.dash_immunity_left_ms() > 0
    }

    fn passes<S: FilterSubject + ?Sized>(&self, object: &S, team: i32, name: &str) -> bool {
        if if object.team() == team { !self.match_team_own } else { !self.match_team_enemy } {
            return false;
        }
        let kind = object.object_type();
        if kind == subject::AREA_EFFECT {
            if !self.match_type_aoe {
                return false;
            }
        } else if kind == subject::PROJECTILE {
            if !self.match_type_projectiles {
                return false;
            }
        } else if kind == subject::GOBLIN_REF {
            if !self.match_type_goblin_ref {
                return false;
            }
        } else if kind == subject::CHARACTER {
            if !(self.match_towers && object.crown_tower()
                || self.match_type_buildings && object.building()
                || self.match_type_characters)
            {
                return false;
            }
        } else {
            return false;
        }

        if (object.tags() & self.filter_tags) != 0 {
            return false;
        }
        if self.filter_dead && !object.alive()
            || self.filter_buildings && object.building()
            || self.filter_hidden && object.hidden()
            || self.filter_underground && object.underground()
            || self.filter_towers && object.crown_tower()
            || self.filter_summoner && object.summoner()
            || self.filter_flying && object.flying()
            || self.filter_if_no_hitpoint_component && !object.has_hit_points()
            || self.filter_princess_towers && object.princess_tower()
            || self.filter_same_objects && object.row_name() == name
            || self.filter_clones && object.is_clone()
        {
            return false;
        }
        if kind != subject::CHARACTER {
            return true;
        }

        let state = object.state();
        if !self.match_attached_children && object.attached_child()
            || self.filter_jumping && state == grid_state::JUMPING
            || self.filter_dash_immune && self.dodging_damage(object, state)
            || self.filter_dragging
                && (state == grid_state::FOLLOWING_REMOVED || state == grid_state::FOLLOWING_REMOVED_BUILDING)
            || self.filter_invisible && object.invisible_counter() > 0
            || self.filter_cloning && state == grid_state::CLONE_SETUP
            || self.filter_pushback_ignore && object.ignores_pushback()
            || self.filter_kamikaze && object.kamikaze()
            || self.filter_ignore_resurrect && object.ignores_resurrect()
        {
            return false;
        }
        if !self.include_characters_with_data.is_empty()
            && !self.include_characters_with_data.contains(object.row_name())
        {
            return false;
        }
        !self.exclude_characters_with_data.contains(object.row_name())
    }
}
