//! The actions keyed by the state being entered, run after it is stored.

use super::{GridStateSetter, GridStateSetterHost, TICK_MS};
use crate::pathfinding::grid_entities::GridEntities;
use crate::pathfinding::grid_entity_state as states;

impl GridStateSetter {
    /// True when a cast with no countdowns fired in the casting entry and the unit went back.
    pub(super) fn enter<W, H>(
        &self,
        w: &mut W,
        host: &mut H,
        old_state: i32,
        new_state: i32,
    ) -> bool
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        match new_state {
            states::STANDING => self.reset_route(host),
            states::ATTACKING => {
                if old_state == states::COMPONENTS_DISABLED {
                    host.following_movement_on(w);
                }
                self.reset_route(host);
            }
            states::FOLLOWING_REMOVED | states::FOLLOWING_REMOVED_BUILDING => {
                if host.following_targeting_on(w) {
                    host.following_drop_reference_out_of_range(w);
                }
                host.following_components(w, false);
            }
            // libg Character_setState 0x12a4c58: entering WAITING_TO_DEPLOY falls through to the disabled state's switch-off.
            states::COMPONENTS_DISABLED | states::WAITING_TO_DEPLOY => host.following_components(w, false),
            states::CLONE_SETUP => {
                if host.movement().is_some() && w.grid(self.owner).movement_component {
                    w.grid_mut(self.owner).movement_active = true;
                }
                self.reset_route(host);
            }
            states::CASTING => {
                self.enter_casting(w, host);
                self.reset_route(host);
                host.casting_orientation(w);
                return self.cast_at_once(w, host, old_state);
            }
            states::MOVING => {
                // libg setState 0x12a573c: entering moving always turns movement on (a Touchdown freeze ends so).
                host.following_movement_on(w);
                self.prepare_route(w, host);
            }
            states::DASHING => self.enter_dash(w, host),
            states::ABILITY_FOLLOW_UP => self.enter_follow_up(w, host),
            states::SPAWN_PATHFIND | states::INGAME_PATHFIND => {
                w.grid_mut(self.owner).pending_damage_amount = 0;
                host.pathfind_entry(w);
                if host.movement().is_some() && w.grid(self.owner).movement_active {
                    host.movement().expect("tested above").stop_pushback();
                }
            }
            states::DEPLOYING => {
                if host.movement().is_some() && w.grid(self.owner).movement_component {
                    w.grid_mut(self.owner).movement_active = true;
                }
                if self.deploy_time_ms >= 0 {
                    let owner = w.grid_mut(self.owner);
                    owner.deploy_countdown = owner.deploy_countdown.max(self.deploy_time_ms);
                }
                host.deploying_entry(w);
            }
            _ => {}
        }
        false
    }

    fn enter_casting<W, H>(&self, w: &mut W, host: &mut H)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        let Some(casting) = self.casting else {
            self.refuse(w, "enters the casting state without an ability");
        };
        let owner = w.grid_mut(self.owner);
        owner.pending_flags |= owner.flag_bits.casting_ability();
        let cast = casting.cast_time_ms / TICK_MS;
        let trigger = casting.trigger_delay_ms / TICK_MS;
        if (cast | trigger) == 0 && !casting.effect {
            self.refuse(
                w,
                "casts with no cast time and no trigger delay, not modelled",
            );
        }
        let timers = host.casting_timers();
        timers.ability_countdown = cast;
        timers.ability_warning_countdown = trigger;
    }

    /// Back to walking is a bare store: no exit, no entry, no gate, so the route stays empty until
    /// the next movement visit; back to any other state is a full change of its own.
    fn cast_at_once<W, H>(&self, w: &mut W, host: &mut H, old_state: i32) -> bool
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        let timers = host.casting_timers();
        if (timers.ability_countdown | timers.ability_warning_countdown) != 0 {
            return false;
        }
        host.casting_effect(w, self);
        if host.casting_timers().ability_countdown > 0
            || w.grid(self.owner).state != states::CASTING
        {
            return false;
        }
        if old_state == states::MOVING {
            w.grid_mut(self.owner).state = states::MOVING;
            return true;
        }
        self.set_state(w, host, self.owner, old_state);
        true
    }

    fn enter_follow_up<W, H>(&self, w: &mut W, host: &mut H)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        let Some(casting) = self.casting else {
            self.refuse(w, "enters the ability's follow-up state without an ability");
        };
        host.casting_timers().ability_countdown = casting.ability_state_duration_ms / TICK_MS;
    }

    fn enter_dash<W, H>(&self, w: &mut W, host: &mut H)
    where
        W: GridEntities + ?Sized,
        H: GridStateSetterHost<W>,
    {
        let owner = w.grid_mut(self.owner);
        owner.pending_flags |= owner.flag_bits.dashing();
        host.dash_entered(w);
        if host.movement().is_none() {
            return;
        }
        self.reset_charge(w, host);
        // A fixed dash distance, which times the dash by its length, is refused with its row.
        let config = self
            .movement_config
            .as_ref()
            .expect("reset_charge tested the columns");
        if config.dash_constant_time >= 1 {
            host.movement().expect("tested above").dash_time_ms = config.dash_constant_time;
        }
        w.grid_mut(self.owner).block_countdown_ms = 0;
    }
}
