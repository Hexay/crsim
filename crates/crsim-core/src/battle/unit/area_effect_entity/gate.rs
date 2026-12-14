//! An area effect's own target test (`accepts`, the constructor's
//! `validatorQueries`); its queries take the world itself as their views (`battle_world/arena.rs`).
//! Gotcha: the validator is asked through `&self`, so the `cloneBuffGateAsked` calls it makes are
//! held in `asked` and told by `flush`, before anything else the caller tells.

use std::cell::RefCell;
use std::sync::Arc;

use crate::battle::data::battle_records::BattleRecords;
use crate::battle::unit::area_effect_data::AreaEffectData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::reference_validator::TYPE_CHARACTER;
use crate::pathfinding::target::validator_queries::ValidatorQueries;

/// What the test reads of a target, as its TargetView answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Probe {
    pub building: bool,
    pub air: bool,
    pub character_type: bool,
    pub clone: bool,
}

/// The arguments of one `cloneBuffGateAsked` call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub buff: String,
    pub clone: EntityRef,
    pub path: Option<&'static str>,
    pub query: i32,
    pub refused: bool,
}

/// The target's probe, None for an object that is not a world entity.
pub fn probe(w: &BattleWorld, target: EntityRef) -> Option<Probe> {
    let e = w.as_we(target)?;
    Some(Probe {
        building: e.view.building,
        air: e.view.air,
        character_type: e.view.entity_type == TYPE_CHARACTER,
        clone: w.as_ch(target).is_some_and(|c| c.clone),
    })
}

/// Over the target's probe.
pub fn accepts_probe(
    data: &AreaEffectData,
    records: &BattleRecords,
    target: EntityRef,
    p: Probe,
    asking: Option<&'static str>,
    asked: &RefCell<Vec<Asked>>,
) -> bool {
    if p.building && data.ignore_buildings {
        return false;
    }
    if let Some(buff) = &data.buff
        && p.clone
    {
        let query = thrown(records.buff(buff)).heal_per_second;
        let refused = query >= 1;
        asked.borrow_mut().push(Asked { buff: buff.clone(), clone: target, path: asking, query, refused });
        if refused {
            return false;
        }
    }
    if !p.character_type {
        return true;
    }
    if data.hits_air {
        return data.hits_ground || p.air;
    }
    !p.air && data.hits_ground
}

/// Tells the held `cloneBuffGateAsked` calls, in order.
pub fn flush(w: &mut BattleWorld, me: EntityRef, asked: &RefCell<Vec<Asked>>) {
    let held = std::mem::take(&mut *asked.borrow_mut());
    for a in held {
        let (tick, id, clone) = (w.tick(), w.base_id(me), w.base_id(a.clone));
        w.events.clone_buff_gate_asked(tick, id, &a.buff, clone, a.path.unwrap_or("null"), a.query, a.refused);
    }
}

/// Where the validator's test reads a target from: the world, or a snapshot taken before a
/// visit that holds the world mutably (AreaDamage).
pub enum Probes<'a> {
    World(&'a BattleWorld),
    Snapshot(Vec<Option<Probe>>),
}

/// The `ValidatorQueries` the constructor installs.
pub struct AreaEffectValidatorQueries<'a> {
    pub probes: Probes<'a>,
    pub data: Arc<AreaEffectData>,
    pub records: Arc<BattleRecords>,
    pub asking: Option<&'static str>,
    pub asked: RefCell<Vec<Asked>>,
}

impl<'a> AreaEffectValidatorQueries<'a> {
    pub fn over_world(w: &'a BattleWorld, me: EntityRef) -> Self {
        let a = w.aoe(me);
        AreaEffectValidatorQueries {
            probes: Probes::World(w),
            data: a.data.clone(),
            records: w.records.clone().expect("a world with records"),
            asking: a.asking,
            asked: RefCell::new(Vec::new()),
        }
    }

    pub fn snapshot(w: &BattleWorld, me: EntityRef) -> AreaEffectValidatorQueries<'static> {
        let a = w.aoe(me);
        let probes = (0..w.slots.len()).map(|i| probe(w, EntityRef(i as u32))).collect();
        AreaEffectValidatorQueries {
            probes: Probes::Snapshot(probes),
            data: a.data.clone(),
            records: w.records.clone().expect("a world with records"),
            asking: a.asking,
            asked: RefCell::new(Vec::new()),
        }
    }
}

impl ValidatorQueries for AreaEffectValidatorQueries<'_> {
    fn non_character_owner_accepts(&self, target: EntityRef) -> bool {
        let p = match &self.probes {
            Probes::World(w) => probe(w, target),
            Probes::Snapshot(s) => s[target.index()],
        }
        .expect("a world entity's view");
        accepts_probe(&self.data, &self.records, target, p, self.asking, &self.asked)
    }
}
