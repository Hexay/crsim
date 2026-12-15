//! Replay plumbing for targeting.jsonl.zst: ids, the sample's world and one probe's chain and
//! state.
#![allow(dead_code)]

pub mod host;
pub mod parse;
pub mod state;

use std::collections::BTreeMap;

use crsim_core::pathfinding::entity_flags::EntityFlags;
use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena};
use crsim_core::pathfinding::target::selection_chain::SelectionChain;
use crsim_core::pathfinding::target::target_view::TargetView;
use crsim_core::pathfinding::target::targeting_state::TargetingState;
use serde_json::{Value, json};

/// GridEntity id <-> EntityRef. A "ghost" is an id the sample names without its entity (a dead
/// previous reference kept, say); it has no arena slot, so reading it panics.
#[derive(Clone, Default)]
pub struct Ids {
    ids: Vec<i32>,
    by_id: BTreeMap<i32, EntityRef>,
}

impl Ids {
    fn add(&mut self, id: i32) -> EntityRef {
        let e = EntityRef(u32::try_from(self.ids.len()).expect("u32"));
        assert!(self.by_id.insert(id, e).is_none(), "duplicate id {id}");
        self.ids.push(id);
        e
    }

    pub fn of(&self, id: i32) -> EntityRef {
        *self
            .by_id
            .get(&id)
            .unwrap_or_else(|| panic!("no entity {id}"))
    }

    pub fn ref_of(&mut self, id: i32) -> EntityRef {
        match self.by_id.get(&id) {
            Some(&e) => e,
            None => self.add(id),
        }
    }

    pub fn id(&self, e: EntityRef) -> i32 {
        self.ids[e.index()]
    }

    pub fn json(&self, e: Option<EntityRef>) -> Value {
        json!(e.map(|e| self.id(e)))
    }
}

pub struct Sample {
    pub ids: Ids,
    pub arena: GridArena,
    pub views: Vec<Option<TargetView>>,
    pub order: Vec<EntityRef>,
    pub cells_wide: i32,
    pub cells_high: i32,
}

impl Sample {
    pub fn new(line: &Value, flag_bits: &'static EntityFlags) -> Self {
        check_flag_bits(&line["flagBits"], flag_bits);
        let mut ids = Ids::default();
        let mut arena = GridArena::default();
        for e in line["entities"].as_array().expect("entities") {
            let mut entity = parse::grid_entity(e);
            entity.flag_bits = flag_bits;
            assert_eq!(ids.add(entity.id), arena.push(entity));
        }
        let mut views = vec![None; arena.entities.len()];
        for v in line["views"].as_array().expect("views") {
            let view = parse::view(v, &ids);
            let at = view.entity.index();
            assert!(views[at].is_none(), "two views of one entity");
            views[at] = Some(view);
        }
        let order = crate::pathfinding_fixture_replay::ints(&line["indexOrder"])
            .into_iter()
            .map(|id| ids.of(id))
            .collect();
        Sample {
            ids,
            arena,
            views,
            order,
            cells_wide: parse::i(&line["arena"]["w"]),
            cells_high: parse::i(&line["arena"]["h"]),
        }
    }

    /// The probe's chain and state copy, as `TargetingProbes.run` builds them (before the run).
    pub fn chain(&mut self, p: &Value) -> (SelectionChain, TargetingState) {
        let dsq = parse::default_selection_queries(&p["defaultSelectionQueries"], &mut self.ids);
        let mut chain = SelectionChain::with_rules(
            parse::i(&p["arenaHeightCells"]),
            dsq,
            parse::rules(&p["rules"]),
        );
        for id in crate::pathfinding_fixture_replay::ints(&p["registered"]) {
            chain.register(self.ids.of(id));
        }
        for id in crate::pathfinding_fixture_replay::ints(&p["towers"]) {
            chain.register_tower(self.ids.of(id));
        }
        chain.seed = crate::common::int(&p["seed"]).map(|id| self.ids.of(id));
        let t = state::read(&p["state"], &mut self.ids);
        assert_eq!(self.ids.id(t.owner), parse::i(&p["ownerId"]), "ownerId");
        (chain, t)
    }
}

/// The fixture's EntityFlags (one per sample) against the tables' bits Rust uses.
fn check_flag_bits(v: &Value, f: &EntityFlags) {
    let rust = json!({
        "dashing": f.dashing(), "charging": f.charging(), "attacking": f.attacking(),
        "noMove": f.no_move(), "noDash": f.no_dash(), "noAttack": f.no_attack(),
        "lockTarget": f.lock_target(), "noSpawnTimer": f.no_spawn_timer(),
        "noCheckCollisions": f.no_check_collisions(), "noCheckAvoidance": f.no_check_avoidance(),
        "noBuffs": f.no_buffs(), "noPushedByEnemy": f.no_pushed_by_enemy(),
        "inactive": f.inactive(), "activating": f.activating(), "hasShield": f.has_shield(),
        "hidden": f.hidden(), "abilityDisabled": f.ability_disabled(),
        "buildingDeathSpawnFindLocation": f.building_death_spawn_find_location(),
        "abilityPostponed": f.ability_postponed(), "noSummon": f.no_summon(),
        "noSpecialAttack": f.no_special_attack(), "hasCapture": f.has_capture(),
        "combatDisabled": f.combat_disabled(), "forceIsGround": f.force_is_ground(),
        "noPushback": f.no_pushback(), "noDamage": f.no_damage(),
        "noGiantbufferChefEnchantment": f.no_giantbuffer_chef_enchantment(),
        "forceIsAir": f.force_is_air(), "captured": f.captured(),
        "disablePhysical": f.disable_physical(), "castingAbility": f.casting_ability(),
        "abilityCasted": f.ability_casted(), "untargetable": f.untargetable(),
        "noPushedByAlly": f.no_pushed_by_ally(), "avoidanceAsObstacle": f.avoidance_as_obstacle(),
        "abilityCooldownPaused": f.ability_cooldown_paused(), "warp": f.warp(),
        "noClone": f.no_clone(), "noMoveAllowAttract": f.no_move_allow_attract(),
        "ignoreRangeExtensionToKeepTarget": f.ignore_range_extension_to_keep_target(),
        "unkillable": f.unkillable(),
    });
    assert_eq!(v, &rust, "fixture flagBits vs EntityFlags::of(tables)");
}

/// The keys of two objects whose values differ, as `key: want -> got` (nested one level).
pub fn diff(want: &Value, got: &Value) -> String {
    let (Some(j), Some(r)) = (want.as_object(), got.as_object()) else {
        return format!("{want} -> {got}");
    };
    let mut keys: Vec<&String> = j.keys().chain(r.keys()).collect();
    keys.sort();
    keys.dedup();
    let mut out = Vec::new();
    for k in keys {
        let (a, b) = (&j.get(k).cloned().unwrap_or(Value::Null), &r.get(k).cloned().unwrap_or(Value::Null));
        if a != b {
            out.push(match (a.is_object(), b.is_object()) {
                (true, true) => format!("{k}{{{}}}", diff(a, b)),
                _ => format!("{k}: {a} -> {b}"),
            });
        }
    }
    out.join(", ")
}
