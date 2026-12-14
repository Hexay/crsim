//! The pre-hook, the action-owner runs and the guard host.
//! split: runs/guard.rs holds the guard host, runs/refusals.rs the run refusals and
//! instigator(), runs/selection.rs the runs' calls into the unit's selection chain.

mod guard;
mod refusals;
mod selection;

pub use guard::*;
pub use selection::*;

use refusals::{
    action_name, instigator, refuse_chain, refuse_clone_or_rider, refuse_rider, refuse_run, throw,
};

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::do_pushback_from_instigator::Columns;
use crate::battle::data::client_17_456;
use crate::battle::unit::area_effect_entity::y_direction;
use crate::battle::unit::attack_chain_run::AttackChainRun;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::blowdart_dart_select_run::BlowdartDartSelectRun;
use crate::battle::unit::cannon_barrage_run::CannonBarrageRun;
use crate::battle::unit::damaging_push_back_run::DamagingPushBackRun;
use crate::battle::unit::dashing_attack_chain_run::DashingAttackChainRun;
use crate::battle::unit::goblin_drill_relocate_run::GoblinDrillRelocateRun;
use crate::battle::unit::knockback_run::KnockbackRun;
use crate::battle::unit::pushback_from_instigator_run::PushbackFromInstigatorRun;
use crate::battle::unit::resetable_area_effect_run::ResetableAreaEffectRun;
use crate::battle::unit::uppercut_run::UppercutRun;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;
use crate::pathfinding::r#move::movement_state::MovementState;

use super::{CharacterEntity, TARGETING_SLOT};

impl CharacterEntity {
    pub fn damage_at_level(&self, base: i32) -> i32 {
        let e = &self.entity;
        level_scaling::scale(
            &ScalingGlobals::standard(),
            base,
            e.packed_level,
            ScalingMode::CardDamage,
            Some(&e.data.rarity),
        )
    }

    pub fn face_toward(&mut self, x: i32, y: i32) {
        let view = &mut self.entity.view;
        let mut facing = [x - view.x, y - view.y];
        fixed_math::normalize(&mut facing, MovementState::DIRECTION_SCALE);
        view.dir_x = facing[0];
        view.dir_y = facing[1];
    }
}

fn instance(w: &mut BattleWorld, action: ActionRef, run: Run) -> ActionInstance {
    ActionInstance::new(w, action, run)
}

pub fn pre_hook(w: &mut BattleWorld, me: EntityRef) {
    world_entity::pre_hook_base(w, me);
    let c = w.ch(me);
    if c.target_queue.is_empty() || !c.entity.base.is_active(TARGETING_SLOT) {
        return;
    }
    let mut taken = None;
    for entry in c.target_queue.clone() {
        if entry[1] >= 1
            && let Some(listed) = w.live_object(entry[0])
        {
            taken = Some(listed);
        }
    }
    w.ch_mut(me).target_queue.clear();
    if let Some(taken) = taken {
        if w.as_we(taken).is_none() {
            crate::refuse!(
                "{} takes {} from its targeting queue, which is not modelled",
                w.ch(me).entity.name(),
                w.slot(taken).class_name()
            );
        }
        world_entity::taunt_reference(w, me, taken, true);
        w.ch_mut(me).entity.targeting.skip_selection_next_visit = true;
    }
    let id = w.base_id(me);
    w.events.target_queue_flushed(w.tick, id);
}

pub fn uppercut(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32, instigator: Option<EntityRef>) -> ActionInstance {
    refuse_clone_or_rider(w, me, &action_name(w, action));
    let cause = self::instigator(w, instigator);
    let run = UppercutRun::new(w, action, me, phase, cause);
    let finished = run.finished_at_start;
    let mut instance = instance(w, action, Run::UppercutRun(Box::new(run)));
    instance.finished |= finished;
    instance
}

pub fn knockback(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32, instigator: Option<EntityRef>) -> ActionInstance {
    refuse_rider(w, me, &action_name(w, action));
    let cause = self::instigator(w, instigator);
    let run = KnockbackRun::new(w, action, me, phase, cause);
    let tags = run.tags_at_start;
    let mut instance = instance(w, action, Run::KnockbackRun(Box::new(run)));
    instance.tags |= tags;
    instance
}

pub fn attack_chain(w: &mut BattleWorld, me: EntityRef, action: ActionRef, holder: EntityRef) -> ActionInstance {
    refuse_chain(w, me, action);
    instance(w, action, Run::AttackChainRun(Box::new(AttackChainRun::new(action, me, holder))))
}

/// Gotcha: the run starts before any holder lists it; `start` gets `holder` and the new serial.
pub fn dashing_attack_chain(w: &mut BattleWorld, me: EntityRef, action: ActionRef, holder: EntityRef) -> ActionInstance {
    refuse_chain(w, me, action);
    let run = DashingAttackChainRun::new(w, action, me);
    let mut made = instance(w, action, Run::DashingAttackChainRun(Box::new(run)));
    let serial = made.serial;
    if let Run::DashingAttackChainRun(run) = &mut made.run {
        run.start(w, holder, serial);
    }
    made
}

pub fn goblin_drill_relocate(w: &mut BattleWorld, me: EntityRef, action: ActionRef, holder: EntityRef) -> ActionInstance {
    if !w.ch(me).entity.data.building {
        crate::refuse!(
            "{} on {}, which is not a building, not modelled",
            action_name(w, action),
            w.ch(me).entity.name()
        );
    }
    let run = GoblinDrillRelocateRun::new(w, action, me, holder);
    instance(w, action, Run::GoblinDrillRelocateRun(Box::new(run)))
}

pub fn pushback_from_instigator(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    _phase: i32,
    instigator: Option<EntityRef>,
    cause_x: i32,
) -> ActionInstance {
    let name = action_name(w, action);
    refuse_rider(w, me, &name);
    let Some(cause) = self::instigator(w, instigator) else {
        crate::refuse!(
            "{name} on {} has a cause that is not an object, not modelled",
            w.ch(me).entity.name()
        );
    };
    let run = PushbackFromInstigatorRun::new(w, action, me, cause, cause_x);
    instance(w, action, Run::PushbackFromInstigatorRun(Box::new(run)))
}

pub fn pushed_from_instigator(w: &mut BattleWorld, me: EntityRef, x: i32, y: i32, columns: &Columns) -> i32 {
    super::push::request(
        w,
        me,
        x,
        y,
        columns.strength,
        columns.forced,
        columns.attack,
        columns.proportional,
        columns.reset_if_stronger,
        columns.invisible,
    )
}

pub fn blowdart_dart_select(w: &mut BattleWorld, me: EntityRef, action: ActionRef, instigator: Option<EntityRef>) -> ActionInstance {
    let run = BlowdartDartSelectRun::new(action, me, instigator);
    instance(w, action, Run::BlowdartDartSelectRun(Box::new(run)))
}

pub fn damaging_push_back(w: &mut BattleWorld, me: EntityRef, action: ActionRef, _phase: i32) -> ActionInstance {
    // 17.456: a carrier pushes as any unit (Ram_crazy_1, crafts MFC/MFI).
    if w.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version())) {
        refuse_clone_or_rider(w, me, &action_name(w, action));
    } else {
        refuse_run(w, me, &action_name(w, action));
    }
    let run = DamagingPushBackRun::new(w, action, me);
    instance(w, action, Run::DamagingPushBackRun(Box::new(run)))
}

pub fn run_charge_action(w: &mut BattleWorld, me: EntityRef) {
    let Some(name) = w.ch(me).entity.data.on_start_charging_action.clone() else {
        return;
    };
    let row = match w.ch(me).charge_action_row {
        Some(row) => row,
        None => {
            let rows = w.actions.clone().expect("the battle's action rows");
            let built = rows.build(&name, &w.binding(me)).unwrap_or_else(|f| throw(f));
            let row = w.adopt(built);
            w.ch_mut(me).charge_action_row = Some(row);
            row
        }
    };
    action_holder::holder_mut(w, me);
    action_holder::schedule_caused(w, me, row, OWN_DELAY, false, Some(me));
}

pub fn cannon_barrage(w: &mut BattleWorld, me: EntityRef, action: ActionRef, phase: i32) -> ActionInstance {
    refuse_run(w, me, &action_name(w, action));
    let run = CannonBarrageRun::new(w, action, me, phase);
    instance(w, action, Run::CannonBarrageRun(Box::new(run)))
}

pub fn resetable_area_effect(
    w: &mut BattleWorld,
    me: EntityRef,
    action: ActionRef,
    phase: i32,
    instigator: Option<EntityRef>,
) -> ActionInstance {
    refuse_run(w, me, &action_name(w, action));
    let cause = self::instigator(w, instigator);
    let run = ResetableAreaEffectRun::new(w, action, me, phase, cause);
    instance(w, action, Run::ResetableAreaEffectRun(Box::new(run)))
}

pub fn drop_container(w: &mut BattleWorld, me: EntityRef, action: ActionRef, area_effect: &str, offset_x: i32, offset_y: i32) {
    let e = &w.ch(me).entity;
    let x = e.view.x + offset_x;
    let y = y_direction(e.side()) * offset_y + e.view.y;
    let name = action_name(w, action);
    w.container_area_effect(me, &name, area_effect, x, y);
}

pub fn deploy_after_registration(w: &mut BattleWorld, me: EntityRef) {
    super::start_deploying(w, me);
    let c = w.ch(me);
    let on = c.entity.base.is_active(TARGETING_SLOT) && !c.waiting();
    world_entity::combat_gate(w, me, on, |w| super::prepare_route(w, me));
}
