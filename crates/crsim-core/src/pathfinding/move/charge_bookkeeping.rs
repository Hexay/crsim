//! What happens to a charge after a displacement: it grows by `step * 1000 / chargeRange` while
//! the entity walks, and is reset whenever it does anything else.

use super::displacement;
use super::movement_chain::MovementChain;
use super::movement_config::MovementConfig;
use super::movement_queries::MovementQueries;
use super::movement_requests::MovementRequests;
use super::movement_state::MovementState;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::math::fixed_math;

const CHARGE_SCALE: i32 = 1000;

#[allow(clippy::too_many_arguments)]
pub fn post_move<W, Q, N, R>(
    component: &mut MovementState,
    w: &mut W,
    owner: EntityRef,
    config: &MovementConfig,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
    step: i32,
    attack_flag: i32,
) where
    W: GridEntities + ?Sized,
    Q: MovementQueries + ?Sized,
    R: MovementRequests<W>,
{
    if step >= 1 && w.grid(owner).state == grid_entity_state::MOVING {
        if component.charge_progress > MovementState::CHARGE_COMPLETE - 1 {
            chain.mark("targeting_lookup");
            if queries.targeting_lookup() {
                chain.mark("targeting_lookup");
                queries.set_charge_strike(true);
            }
        } else {
            let mut range = config.charge_range;
            if range == 0 {
                chain.mark("modifier_component");
                range = if queries.has_modifier_component() {
                    queries.charge_range_from_modifiers()
                } else {
                    0
                };
            }
            if range != 0 {
                component.charge_progress +=
                    fixed_math::div_or_zero(step.max(0) * CHARGE_SCALE, range);
            } else {
                chain.mark("modifier_component");
                component.charge_progress = MovementState::CHARGE_INACTIVE;
                clear_charge_strike(queries, chain);
            }
            if component.charge_progress >= MovementState::CHARGE_COMPLETE {
                chain.start_charging(w, component);
            }
        }
    } else if (attack_flag & 1) != 0
        || w.grid(owner).state == grid_entity_state::JUMPING
        || w.grid(owner).state == grid_entity_state::CLONE_SETUP
    {
        // An attack pushback, a jump and clone setup all leave the charge exactly as it was.
    } else {
        reset_charge(component, config, queries, chain);
    }
    if component.charge_progress >= MovementState::CHARGE_COMPLETE {
        displacement::mark_charging(w, owner);
    }
}

pub fn reset_charge<Q, N, R>(
    component: &mut MovementState,
    config: &MovementConfig,
    queries: &mut Q,
    chain: &mut MovementChain<'_, N, R>,
) where
    Q: MovementQueries + ?Sized,
{
    if config.charge_range != 0 {
        component.charge_progress = 0;
        clear_charge_strike(queries, chain);
        return;
    }
    chain.mark("modifier_component");
    if queries.has_modifier_component() && queries.charge_range_from_modifiers() != 0 {
        component.charge_progress = 0;
    } else {
        component.charge_progress = MovementState::CHARGE_INACTIVE;
    }
    clear_charge_strike(queries, chain);
}

fn clear_charge_strike<Q, N, R>(queries: &mut Q, chain: &mut MovementChain<'_, N, R>)
where
    Q: MovementQueries + ?Sized,
{
    chain.mark("movement_byte");
    if queries.targeting_present() {
        queries.set_charge_strike(false);
    }
}
