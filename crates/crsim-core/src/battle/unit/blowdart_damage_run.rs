//! A blowdart's damage run on its target: the amount and side its controller's copy sets, its
//! clock and the re-trigger that raises it.

use crate::battle::action::action_holder;
use crate::battle::action::action_instance::finish_base;
use crate::battle::action::action_owner::OwnerClass;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::action::blowdart_damage::BlowdartDamage;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::blowdart_controller_run::BlowdartControllerRunCopy;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;

const STEP_MS: i32 = 50;

#[derive(Clone, Debug, Default)]
pub struct BlowdartDamageRun {
    /// The BlowdartDamage action.
    pub damage: ActionRef,
    pub owner: EntityRef,
    pub clock_ms: i32,
    pub amount: i32,
    /// -1 until raised (`new` sets it).
    pub side: i32,
    pub left_ms: i32,
    pub thrower: i32,
}

fn damage_of(w: &BattleWorld, damage: ActionRef) -> BlowdartDamage {
    let tree = w.tree(damage.tree);
    let Action::BlowdartDamage(d) = tree.get(tree.resolve(damage.id)) else {
        panic!("a BlowdartDamage action");
    };
    d.clone()
}

impl BlowdartDamageRun {
    pub fn new(
        w: &mut BattleWorld,
        damage: ActionRef,
        owner: EntityRef,
        instigator: Option<EntityRef>,
    ) -> Self {
        let mut run = BlowdartDamageRun { damage, owner, side: -1, ..Default::default() };
        run.left_ms = run.duration(w);
        let copy = run.copy(w, instigator);
        run.raise(w, instigator, &copy);
        run.thrower = copy.thrower;
        run
    }

    fn raise(
        &mut self,
        w: &mut BattleWorld,
        instigator: Option<EntityRef>,
        copy: &BlowdartControllerRunCopy,
    ) {
        let raised = self.amount(w, instigator, copy);
        if raised > self.amount {
            self.amount = raised;
            self.side = w.aoe(cause_area(w, instigator)).side;
        }
    }

    fn duration(&self, w: &BattleWorld) -> i32 {
        let columns = damage_of(w, self.damage).columns;
        if w.we(self.owner).target_view.crown_tower(w) && columns.crown_tower_duration_ms != -1 {
            columns.crown_tower_duration_ms
        } else {
            columns.duration_ms
        }
    }

    fn copy(&self, w: &BattleWorld, instigator: Option<EntityRef>) -> BlowdartControllerRunCopy {
        let damage = damage_of(w, self.damage);
        let cause = instigator.and_then(|i| action_holder::owner(w, i));
        if let (Some(instigator), Some(area)) = (instigator, cause)
            && OwnerClass::of(w, area) == OwnerClass::AreaEffect
        {
            let area_id = w.base_id(area);
            for run in action_holder::holder(w, instigator).map_or(&[][..], |h| &h.running[..]) {
                if let Run::BlowdartControllerRunCopy(copy) = &run.run
                    && w.tree(run.action.tree).get(run.action.id).name() == damage.columns.controller
                    && copy.area_id == area_id
                {
                    return (**copy).clone();
                }
            }
        }
        crate::refuse!(
            "{} started by something other than a poison area, not modelled",
            damage.row.name
        )
    }

    fn amount(
        &self,
        w: &mut BattleWorld,
        instigator: Option<EntityRef>,
        copy: &BlowdartControllerRunCopy,
    ) -> i32 {
        let area = w.aoe(cause_area(w, instigator));
        let columns = damage_of(w, self.damage).columns;
        let mut scaled = level_scaling::scale(
            &ScalingGlobals::standard(),
            columns.damage_list[copy.level_index as usize],
            area.packed_level,
            ScalingMode::CardDamage,
            Some(&area.data.rarity),
        );
        if w.we(self.owner).target_view.crown_tower(w) && columns.crown_damage_multiplier >= 1 {
            scaled = scaled * columns.crown_damage_multiplier / 100;
        }
        scaled
    }

    pub fn same_run(
        &self,
        w: &BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        instigator: Option<EntityRef>,
    ) -> bool {
        self.copy(w, instigator).thrower == self.thrower
    }

    pub fn retrigger(
        &mut self,
        w: &mut BattleWorld,
        _holder: EntityRef,
        _serial: u32,
        instigator: Option<EntityRef>,
    ) {
        self.left_ms = self.duration(w);
        let copy = self.copy(w, instigator);
        self.raise(w, instigator, &copy);
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        self.clock_ms += STEP_MS;
        self.left_ms -= STEP_MS;
        let hit_speed_ms = damage_of(w, self.damage).columns.hit_speed_ms;
        if self.clock_ms % hit_speed_ms == 0 && w.we(self.owner).hit_points.is_some() {
            let side = if w.hits.blowdart_poison_sideless { -1 } else { self.side };
            w.hits.deal_queued_damage(self.owner, self.amount, 0, 0, side);
        }
        if self.left_ms <= 0 {
            finish_base(w, holder, serial);
        }
    }
}

/// The instigator's owning area effect: copy() has refused any other cause.
fn cause_area(w: &BattleWorld, instigator: Option<EntityRef>) -> EntityRef {
    instigator.and_then(|i| action_holder::owner(w, i)).expect("a poison area cause")
}
