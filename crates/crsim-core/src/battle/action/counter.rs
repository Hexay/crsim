//! A counter: its timers, its two actions, its damage key, defense scalar, filter, range and
//! switches; its run hears the hits its owner takes and its Host says what it counters.

use std::sync::Arc;

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner::{self, OwnerClass};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionId};
use crate::battle::action::damage_heard::DamageHeard;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::character_entity;
use crate::battle::unit::{area_effect_entity, world_entity};
use crate::pathfinding::grid_entities::EntityRef;

const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Counter$Columns", rename_all = "camelCase")]
pub struct CounterColumns {
    pub duration_ms: i32,
    pub cooldown_ms: i32,
    pub trigger_count: i32,
    pub self_action: Option<ActionId>,
    pub instigator_action: Option<ActionId>,
    pub damage_key: i32,
    pub defense_scalar: i32,
    pub included_filter: Option<Arc<GameObjectFilter>>,
    pub attacker_range_threshold: i32,
    pub counter_flying: bool,
    pub deploy_active: bool,
    /// 17.456 ActionDamageReaction: see `CounterRun::reaction_heard`.
    #[serde(skip)]
    pub reaction: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "Counter", rename_all = "camelCase")]
pub struct Counter {
    pub row: ActionRow,
    pub columns: CounterColumns,
}

impl Counter {
    pub fn new(row: ActionRow, columns: CounterColumns) -> Self {
        Counter { row, columns }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = Run::CounterRun(Box::default());
        Some(ActionInstance::new(w, me, run))
    }
}

/// Dispatched on the host
/// `ActionOwner.counterHost(action)` answered (only a character's).
pub fn host_counter_target(
    w: &mut BattleWorld,
    host: EntityRef,
    action: ActionRef,
    columns: &CounterColumns,
    source: Option<EntityRef>,
) -> Option<EntityRef> {
    match OwnerClass::of(w, host) {
        OwnerClass::Character => character_entity::counter_target(w, host, action, columns, source),
        _ => unreachable!("only a character answers counterHost"),
    }
}

/// `Counter.Run`.
#[derive(Clone, Debug, Default)]
pub struct CounterRun {
    pub elapsed_ms: i32,
    pub cooldown_ms: i32,
    pub counters: i32,
}

/// Is `CounterRun::default()`.
impl CounterRun {
    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let columns = &row(&tree, me).columns;
        if columns.duration_ms >= 1 {
            self.elapsed_ms += STEP_MS;
            if self.elapsed_ms >= columns.duration_ms {
                instance::finish(w, holder, serial);
                return;
            }
        }
        if self.cooldown_ms >= 1 {
            self.cooldown_ms = self.cooldown_ms.max(STEP_MS) - STEP_MS;
        }
    }

    pub fn damage_heard(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        hit: &mut DamageHeard,
    ) {
        if self.cooldown_ms >= 1 {
            return;
        }
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let columns = &row(&tree, me).columns;
        // A reaction hears Reflected and NoCounter hits too.
        if columns.reaction {
            reaction_heard(w, holder, serial, columns, hit.source);
            return;
        }
        if hit.no_counter || hit.reflected {
            return;
        }
        let Some(source) = hit.source else {
            return;
        };
        let owner = action_holder::owner(w, holder).expect("a counter's holder has an owner");
        let host = action_owner::counter_host(w, owner, me);
        let Some(struck) = host_counter_target(w, host, me, columns, Some(source)) else {
            return;
        };
        self.cooldown_ms = columns.cooldown_ms;
        let context = instance::context(w, holder, serial);
        if let Some(self_action) = columns.self_action {
            let cause = spawn_host::action_holder(w, source);
            action_holder::schedule_with_context(
                w,
                holder,
                me.sibling(self_action),
                OWN_DELAY,
                false,
                Some(cause),
                context,
            );
        }
        if let Some(instigator_action) = columns.instigator_action {
            let name = tree.get(instigator_action).row().expect("an instigator action is a row").name.clone();
            let built = built_on_instigator(w, struck, &name);
            action_holder::schedule_with_context(
                w,
                struck,
                built,
                OWN_DELAY,
                false,
                Some(holder),
                context,
            );
        }
        if columns.damage_key != 0
            && let Some(context) = context
        {
            w.context_mut(context).write(false, columns.damage_key, hit.amount);
        }
        if columns.trigger_count >= 1 {
            self.counters += 1;
            if self.counters >= columns.trigger_count {
                instance::finish(w, holder, serial);
            }
        }
        hit.amount = hit.amount * columns.defense_scalar / 100;
    }
}

/// Crafts MDK, MDR-MDU (Valkyrie_crazy_2): every hit, damage-over-time ticks included, runs InstigatorAction
/// on the reacting unit, reading its expressions on the hit's creator, so Valkyrie_crazy_2_throw_axe aims at
/// it: an attacker, an area effect (Zap, Poison), a projectile's owner (a tower, the king for a Rocket) or,
/// for an ownerless one, the area effect that launched it (Lightning). No creator (MDR t1538: Zap2's bolt
/// after its launcher ended) is no reaction. No range, filter or cooldown applies.
/// Crafts SVA, SVD: a reflected hit reacts too (the reflecting unit is the
/// creator); a projectile spawned by an impact is created by its parent while that is in the battle (SVD's
/// Firecracker sparks; SVA t1827 rules out the spark itself). Never started at once (libg
/// ActionDamageReaction_trigger 0x12d762c): a reflected hit drained after the closing pass starts its action
/// in the next one (`HolderPasses::drain_again`; SVA t5140).
fn reaction_heard(w: &mut BattleWorld, holder: EntityRef, serial: u32, columns: &CounterColumns, source: Option<EntityRef>) {
    let me = instance::action(w, holder, serial);
    let tree = w.tree(me.tree);
    if columns.self_action.is_some() {
        crate::refuse!("{} reacts to damage with a SelfAction, which is not modelled", row(&tree, me).row.name);
    }
    let Some(instigator_action) = columns.instigator_action else {
        return;
    };
    let name = tree.get(instigator_action).row().expect("an instigator action is a row").name.clone();
    let creator = match source.map(|s| (s, w.slot(s))) {
        // A hop with no context source relaunches with the bolt itself as source (0x12b787c): audit2 t2928.
        Some((s, Slot::Projectile(p))) if p.owner_id == w.base_id(s) => Some(s),
        Some((_, Slot::Projectile(p))) => p.owner.or(p.area_launcher).or(p.impact_parent),
        other => other.map(|(s, _)| s),
    };
    let Some(creator) = creator else {
        return;
    };
    if w.as_we(creator).is_none() && w.as_aoe(creator).is_none() && w.as_proj(creator).is_none() {
        crate::refuse!("{name} reacts to a hit whose creator is neither a unit, an area effect nor a projectile, not modelled");
    }
    // Built on and queued to the creator's holder (libg 0x12d762c schedules on FUN_012af6c0(source), so the
    // creator's pending pass starts it: crafts VK1, VK4), caused by the reacting unit (it launches there).
    let instigator = spawn_host::action_holder(w, creator);
    let built = built_on_instigator(w, instigator, &name);
    let context = instance::context(w, holder, serial);
    action_holder::schedule_with_context(w, instigator, built, OWN_DELAY, false, Some(holder), context);
}

/// A damage-over-time tick or a reflected hit on `target` (neither reaches `damage_heard`) heard by its
/// running reactions.
pub fn reactions_heard(w: &mut BattleWorld, target: EntityRef, source: Option<EntityRef>) {
    let Some(h) = action_holder::holder(w, target) else {
        return;
    };
    let reactions: Vec<(u32, CounterColumns)> = h
        .running
        .iter()
        .filter(|i| !i.finished)
        .filter_map(|i| match w.tree(i.action.tree).get(i.action.id) {
            Action::Counter(a) if a.columns.reaction => Some((i.serial, a.columns.clone())),
            _ => None,
        })
        .collect();
    for (serial, columns) in reactions {
        reaction_heard(w, target, serial, &columns, source);
    }
}

/// Native-derived: the action a counter hands the instigator reads its expressions on the
/// instigator, as a resolved object's action does (ronin_reflect_stun_filter, offA-13/15).
/// The sibling of the counter's own tree would read the counter's owner.
fn built_on_instigator(w: &mut BattleWorld, struck: EntityRef, name: &str) -> ActionRef {
    let owner = action_holder::owner(w, struck).expect("a struck holder has an owner");
    if w.as_proj(owner).is_some() {
        crate::battle::projectile::projectile_entity::build_own(w, owner, name)
    } else if w.as_aoe(owner).is_some() {
        area_effect_entity::build_action(w, owner, name)
    } else {
        world_entity::build_action(w, owner, name)
    }
}

fn row(tree: &crate::battle::action::battle_action::ActionTree, me: ActionRef) -> &Counter {
    let Action::Counter(a) = tree.get(me.id) else {
        unreachable!("a Counter run's action is a Counter")
    };
    a
}
