//! The actions keyed by the state being left, and the charge reset they share with the dash entry.

use super::{GridStateSetter, GridStateSetterHost};
use crate::pathfinding::grid_entities::GridEntities;
use crate::pathfinding::grid_entity_state as states;
use crate::pathfinding::r#move::movement_state::MovementState;

impl GridStateSetter {
    pub(super) fn exit<W, H>(&self, w: &mut W, host: &mut H, old_state: i32, new_state: i32)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        match old_state {
            states::ATTACKING => {
                if host.targeting().is_some()
                    && (!self.targeting_switched_on || host.targeting_switched_on(w))
                {
                    host.targeting().expect("tested above").target_lost_timer_ms = 0;
                }
                host.attacking_exit(w);
            }
            states::DEPLOYING | states::SPAWN_PATHFIND | states::INGAME_PATHFIND => {
                if new_state != states::CLONE_SETUP {
                    w.grid_mut(self.owner).deploy_countdown = 0;
                }
            }
            states::CASTING => self.exit_casting(w, host),
            states::DASHING => {
                if self.dash_exit {
                    host.dash_exit_end(w);
                }
                host.dash_exited(w);
            }
            states::FOLLOWING_REMOVED | states::FOLLOWING_REMOVED_BUILDING => {
                self.exit_pulled(w, host, new_state)
            }
            states::CLONE_SETUP if host.movement().is_some() => {
                self.reset_route(host);
                let movement = host.movement().expect("tested above");
                movement.explicit_x = -1;
                movement.explicit_y = -1;
            }
            _ => {}
        }
    }

    /// The reference check reads the targeting component as it was before the switch.
    fn exit_pulled<W, H>(&self, w: &mut W, host: &mut H, new_state: i32)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        let targeting_was_on = host.following_targeting_on(w);
        host.following_components(w, true);
        if host.movement().is_some() {
            let movement = host.movement().expect("tested above");
            movement.explicit_x = -1;
            movement.explicit_y = -1;
            movement.move_time_ms = 0;
            movement.move_time_ms_copy = 0;
            self.reset_charge(w, host);
            host.movement().expect("tested above").stop_pushback();
            if targeting_was_on {
                host.following_drop_reference_out_of_range(w);
            }
        }
        // Set up as a clone, the unit is not tested on its cell: it stays where the hook had it.
        if new_state == states::CLONE_SETUP {
            return;
        }
        host.following_stand_or_relocate(w);
    }

    fn exit_casting<W, H>(&self, w: &mut W, host: &mut H)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        if let Some(casting) = self.casting
            && host.casting_timers().ability_warning_countdown >= 1
            && !casting.champion_clone
        {
            let owner = w.grid_mut(self.owner);
            owner.pending_flags |= owner.flag_bits.ability_cooldown_paused();
            host.casting_timers().ability_ready = true;
        }
        if host.movement().is_some() {
            self.reset_charge(w, host);
        }
    }

    /// Asked only with a movement component.
    pub(super) fn reset_charge<W, H>(&self, w: &mut W, host: &mut H)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        let Some(config) = self.movement_config.as_ref() else {
            panic!(
                "the setter of {} has no movement columns to reset a charge by",
                w.grid(self.owner).name
            );
        };
        let charges = config.charge_range != 0
            || (self.charge_range_from_modifiers && host.charge_range_from_modifiers(w) != 0);
        host.movement()
            .expect("a movement component")
            .charge_progress = if charges {
            0
        } else {
            MovementState::CHARGE_INACTIVE
        };
        if let Some(targeting) = host.targeting() {
            targeting.charge_strike = false;
        }
    }
}
