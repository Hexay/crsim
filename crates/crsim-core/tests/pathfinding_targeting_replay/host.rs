//! The replay host: the sample's arena and views, answering every battle question (validator
//! queries, acceptances, the deprioritizing test) from one run's recorded `calls`, and logging the
//! questions Rust asked in the recorder's `{method, args, result}` shape.

use std::cell::RefCell;
use std::collections::HashMap;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::target::selection_chain::SelectionChainHost;
use crsim_core::pathfinding::target::target_view::{TargetView, TargetViews};
use crsim_core::pathfinding::target::validator_queries::{
    StandardValidatorQueries, ValidatorQueries,
};
use serde_json::{Value, json};

use super::{Ids, Sample};

/// Answers by `(method, args)`; a key asked again takes its next recorded answer (the last once
/// they run out), so a battle answer that changed mid-run still replays in order.
type Answers<'a> = HashMap<(String, String), (Vec<&'a Value>, usize)>;

pub struct Recorder<'a> {
    ids: &'a Ids,
    answers: RefCell<Answers<'a>>,
    pub log: RefCell<Vec<Value>>,
    pub unrecorded: RefCell<Vec<String>>,
}

impl<'a> Recorder<'a> {
    pub fn new(calls: &'a Value, ids: &'a Ids) -> Self {
        let mut answers = Answers::new();
        for c in calls.as_array().expect("calls") {
            let key = (c["method"].as_str().expect("method").to_string(), c["args"].to_string());
            answers.entry(key).or_default().0.push(&c["result"]);
        }
        Recorder {
            ids,
            answers: RefCell::new(answers),
            log: RefCell::new(Vec::new()),
            unrecorded: RefCell::new(Vec::new()),
        }
    }

    fn ask(&self, method: &str, args: Value) -> Option<&'a Value> {
        let key = (method.to_string(), args.to_string());
        let answer = self.answers.borrow_mut().get_mut(&key).map(|(all, next)| {
            let a = all[(*next).min(all.len() - 1)];
            *next += 1;
            a
        });
        let logged = answer.cloned().unwrap_or_else(|| json!("<unrecorded>"));
        if answer.is_none() {
            self.unrecorded.borrow_mut().push(format!("{method}{args}"));
        }
        self.log
            .borrow_mut()
            .push(json!({"method": method, "args": args, "result": logged}));
        answer
    }

    fn flag(&self, method: &str, args: Value, standard: bool) -> bool {
        self.ask(method, args)
            .map_or(standard, |v| v.as_bool().expect("bool answer"))
    }

    fn int(&self, method: &str, args: Value, standard: i32) -> i32 {
        self.ask(method, args)
            .map_or(standard, |v| crate::common::int(v).expect("int answer"))
    }

    fn id(&self, e: EntityRef) -> i32 {
        self.ids.id(e)
    }
}

const STANDARD: StandardValidatorQueries = StandardValidatorQueries;

impl ValidatorQueries for Recorder<'_> {
    fn avatar_count(&self) -> i32 {
        self.int("avatarCount", json!([]), STANDARD.avatar_count())
    }

    fn excluded_config_key(&self) -> Option<&str> {
        match self.ask("excludedConfigKey", json!([])) {
            Some(v) => v.as_str(),
            None => STANDARD.excluded_config_key(),
        }
    }

    fn owner_ignores(&self, target_id: i32) -> bool {
        self.flag("ownerIgnores", json!([target_id]), false)
    }

    fn maps_to_tower_slot(&self, target: EntityRef) -> bool {
        self.flag("mapsToTowerSlot", json!([self.id(target)]), false)
    }

    fn non_character_owner_accepts(&self, target: EntityRef) -> bool {
        self.flag("nonCharacterOwnerAccepts", json!([self.id(target)]), false)
    }

    fn attack_sequence_rejects(&self, target: EntityRef) -> bool {
        self.flag("attackSequenceRejects", json!([self.id(target)]), false)
    }

    fn carries_ignored_buff(&self, target: EntityRef) -> bool {
        self.flag("carriesIgnoredBuff", json!([self.id(target)]), false)
    }

    fn pending_damage_buff_holds(&self, target: EntityRef) -> bool {
        self.flag("pendingDamageBuffHolds", json!([self.id(target)]), false)
    }

    fn pending_damage_is_recent(&self, target: EntityRef, duration: i32) -> bool {
        self.flag("pendingDamageIsRecent", json!([self.id(target), duration]), false)
    }

    fn committed_damage(&self, target: EntityRef, key: i32) -> i32 {
        self.int("committedDamage", json!([self.id(target), key]), 0)
    }

    fn pending_damage_accepted(&self, target: EntityRef, amount: i32) -> bool {
        self.flag("pendingDamageAccepted", json!([self.id(target), amount]), false)
    }

    fn unkillable(&self, target: EntityRef) -> bool {
        self.flag("unkillable", json!([self.id(target)]), false)
    }
}

pub struct Host<'a> {
    arena: GridArena,
    views: Vec<Option<TargetView>>,
    pub rec: Recorder<'a>,
    pub starting_attacks: i32,
}

impl<'a> Host<'a> {
    /// A fresh copy of the sample's world over one run's recorded answers.
    pub fn new(sample: &'a Sample, calls: &'a Value) -> Self {
        Host {
            arena: sample.arena.clone(),
            views: sample.views.clone(),
            rec: Recorder::new(calls, &sample.ids),
            starting_attacks: 0,
        }
    }
}

impl GridEntities for Host<'_> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.arena.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.arena.grid_mut(entity)
    }
}

impl TargetViews for Host<'_> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        self.views[entity.index()]
            .as_ref()
            .unwrap_or_else(|| panic!("no view of {}", self.rec.id(entity)))
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        let id = self.rec.id(entity);
        self.views[entity.index()]
            .as_mut()
            .unwrap_or_else(|| panic!("no view of {id}"))
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        let args = json!([self.rec.id(entity), self.rec.ids.json(asker), area_query]);
        self.rec.flag("acceptance", args, true)
    }
}

impl SelectionChainHost for Host<'_> {
    fn validator_queries(&self) -> &impl ValidatorQueries {
        &self.rec
    }

    fn deprioritizing_buff_carrier(&self, candidate: EntityRef) -> bool {
        self.rec
            .flag("deprioritizing", json!([self.rec.id(candidate)]), false)
    }

    fn starting_attack(&mut self, _t: &mut crsim_core::pathfinding::target::targeting_state::TargetingState) {
        self.starting_attacks += 1;
    }
}
