//! The state setter of one grid-driven unit: the interrupt guard, then exit actions, the store,
//! entry actions and the one combat gate every change ends with.
//! split: grid_state_setter/exit.rs holds the exit actions and the charge reset,
//! grid_state_setter/enter.rs the entry actions.
//!
//! The setter holds the unit's values and which of its optional hooks are set; the unit's
//! components and every hook's behaviour come from a `GridStateSetterHost`.

mod enter;
mod exit;

use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::r#move::movement_config::MovementConfig;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::state_setter::StateSetter;
use crate::pathfinding::state::state_timers::StateTimers;
use crate::pathfinding::target::targeting_state::TargetingState;

const TICK_MS: i32 = 50;

/// `GridStateSetter.Casting`'s values; its timers, combat gate and effect are host methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Casting {
    pub cast_time_ms: i32,
    pub trigger_delay_ms: i32,
    pub champion_clone: bool,
    pub ability_state_duration_ms: i32,
    /// Whether the casting has an effect.
    pub effect: bool,
}

impl Casting {
    /// The five-argument constructor: no follow-up state, no effect.
    pub fn new(cast_time_ms: i32, trigger_delay_ms: i32, champion_clone: bool) -> Self {
        Casting::with_state_duration(cast_time_ms, trigger_delay_ms, champion_clone, 0)
    }

    /// The six-argument constructor: no effect.
    pub fn with_state_duration(
        cast_time_ms: i32,
        trigger_delay_ms: i32,
        champion_clone: bool,
        ability_state_duration_ms: i32,
    ) -> Self {
        Casting {
            cast_time_ms,
            trigger_delay_ms,
            champion_clone,
            ability_state_duration_ms,
            effect: false,
        }
    }
}

/// The unit's components and the setter's callbacks, `Following` and `DashExit`.
/// Each hook is asked only when the setter says it is set; the defaults are no-ops.
/// The gates and the effect get the setter, so they can change the state again.
pub trait GridStateSetterHost<W: GridEntities + ?Sized> {
    /// None when the unit has no movement component. In a movement visit it is the visit's own
    /// component, which the request hands in (see `MovementRequests`).
    fn movement(&mut self) -> Option<&mut MovementState>;

    /// None when the unit has no targeting component.
    fn targeting(&mut self) -> Option<&mut TargetingState>;

    /// `Casting.timers`, asked only with a casting.
    fn casting_timers(&mut self) -> &mut StateTimers;

    /// `chains.get().prepareRoute()`: a fresh chain over the unit's current reference, preparing
    /// the component `movement` answers with.
    fn prepare_route(&mut self, w: &mut W);

    fn targeting_switched_on(&mut self, _w: &W) -> bool {
        true
    }

    fn charge_range_from_modifiers(&mut self, _w: &W) -> i32 {
        0
    }

    fn deploying_entry(&mut self, _w: &mut W) {}

    fn attacking_exit(&mut self, _w: &mut W) {}

    fn pathfind_entry(&mut self, _w: &mut W) {}

    fn ingame_pathfind_exit_gate(&mut self, _w: &mut W, _setter: &GridStateSetter) {}

    fn tail_gate(&mut self, _w: &mut W, _setter: &GridStateSetter) {}

    fn casting_combat_gate(&mut self, _w: &mut W, _setter: &GridStateSetter) {}

    fn casting_effect(&mut self, _w: &mut W, _setter: &GridStateSetter) {}

    fn casting_orientation(&mut self, _w: &mut W) {}

    fn following_components(&mut self, _w: &mut W, _on: bool) {}

    fn following_movement_on(&mut self, _w: &mut W) {}

    fn following_targeting_on(&mut self, _w: &W) -> bool {
        false
    }

    fn following_drop_reference_out_of_range(&mut self, _w: &mut W) {}

    fn following_stand_or_relocate(&mut self, _w: &mut W) {}

    fn following_tail_gate(&mut self, _w: &mut W, _setter: &GridStateSetter) {}

    fn dash_exit_chain(&mut self, _w: &mut W, _new_state: i32) -> bool {
        false
    }

    fn dash_exit_end(&mut self, _w: &mut W) {}

    /// Every exit from the dashing state (17.456 OnAfterDashAction).
    fn dash_exited(&mut self, _w: &mut W) {}

    /// Every entry into the dashing state (17.456 OnStartingDashAction).
    fn dash_entered(&mut self, _w: &mut W) {}
}

/// The bool fields mark the optional hooks: true where the hook is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridStateSetter {
    pub owner: EntityRef,
    /// -1 for a setter that seeds none.
    pub deploy_time_ms: i32,
    pub movement_config: Option<MovementConfig>,
    pub targeting_switched_on: bool,
    pub following: bool,
    pub casting: Option<Casting>,
    pub charge_range_from_modifiers: bool,
    pub ingame_pathfind_exit_gate: bool,
    pub tail_gate: bool,
    pub dash_exit: bool,
}

impl GridStateSetter {
    /// The six-argument constructor; the four- and five-argument ones pass -1 and None.
    pub fn new(
        owner: EntityRef,
        deploy_time_ms: i32,
        movement_config: Option<MovementConfig>,
    ) -> Self {
        GridStateSetter {
            owner,
            deploy_time_ms,
            movement_config,
            targeting_switched_on: false,
            following: false,
            casting: None,
            charge_range_from_modifiers: false,
            ingame_pathfind_exit_gate: false,
            tail_gate: false,
            dash_exit: false,
        }
    }

    /// This setter as a `StateSetter` over the unit's host.
    pub fn with_host<'s, H>(&'s self, host: &'s mut H) -> BoundGridStateSetter<'s, H> {
        BoundGridStateSetter { setter: self, host }
    }

    pub fn set_state<W, H>(&self, w: &mut W, host: &mut H, entity: EntityRef, new_state: i32)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        if entity != self.owner {
            panic!(
                "the setter of {} was asked about {}",
                w.grid(self.owner).name,
                w.grid(entity).name
            );
        }
        let old_state = w.grid(self.owner).state;
        if old_state == new_state {
            return;
        }
        if w.grid(self.owner).deploy_countdown >= 1 && !interrupts_deployment(new_state) {
            return;
        }
        let hook = hook_state(old_state) || hook_state(new_state);
        if hook && !self.following {
            self.refuse(
                w,
                "is asked into or out of a hook's state, not modelled for it",
            );
        }
        if old_state == states::DASHING && self.dash_exit && host.dash_exit_chain(w, new_state) {
            return;
        }
        self.exit(w, host, old_state, new_state);
        w.grid_mut(self.owner).state = new_state;
        if self.enter(w, host, old_state, new_state) {
            // The cast fired in the entry and its change back ran the combat gate.
            return;
        }
        let mut gated = false;
        if (old_state == states::CASTING || new_state == states::CASTING) && self.casting.is_some()
        {
            host.casting_combat_gate(w, self);
            gated = true;
        }
        if hook {
            host.following_tail_gate(w, self);
            gated = true;
        }
        if old_state == states::INGAME_PATHFIND && self.ingame_pathfind_exit_gate {
            host.ingame_pathfind_exit_gate(w, self);
            gated = true;
        }
        if !gated && self.tail_gate {
            host.tail_gate(w, self);
        }
    }

    /// Storing a reference asks for the same preparation as entering the moving state.
    pub fn prepare_route<W, H>(&self, w: &mut W, host: &mut H)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        if host.movement().is_none() {
            return;
        }
        host.prepare_route(w);
    }

    fn reset_route<W, H>(&self, host: &mut H)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        let Some(movement) = host.movement() else {
            return;
        };
        movement.route.clear();
        movement.route_leads_away = 0;
    }

    /// Panics with a refusal (an unsupported case) naming the owner.
    fn refuse<W: GridEntities + ?Sized>(&self, w: &W, what: &str) -> ! {
        std::panic::panic_any(crsim_tables::Refusal::new(format!(
            "{} {what}",
            w.grid(self.owner).name
        )))
    }
}

fn hook_state(state: i32) -> bool {
    state == states::FOLLOWING_REMOVED
        || state == states::FOLLOWING_REMOVED_BUILDING
        || state == states::COMPONENTS_DISABLED
}

fn interrupts_deployment(state: i32) -> bool {
    state == states::CLONE_SETUP
        || state == states::FOLLOWING_REMOVED
        || state == states::FOLLOWING_REMOVED_BUILDING
}

pub struct BoundGridStateSetter<'s, H> {
    pub setter: &'s GridStateSetter,
    pub host: &'s mut H,
}

impl<W: GridEntities + ?Sized, H: GridStateSetterHost<W>> StateSetter<W>
    for BoundGridStateSetter<'_, H>
{
    fn set_state(&mut self, w: &mut W, entity: EntityRef, new_state: i32) {
        self.setter.set_state(w, self.host, entity, new_state);
    }
}
