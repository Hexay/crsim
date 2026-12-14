//! Damage that lands on an area: the victims, collected in id order through the shared validator,
//! and what each takes (split rounded up, crown-tower damage, floor of one, optional push).

use super::damage_result::DamageResult;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::shape_tests;
use crate::pathfinding::index::spatial_index::SpatialIndex;
use crate::pathfinding::target::reference_validator;
use crate::pathfinding::target::target_view::TargetViews;
use crate::pathfinding::target::targeting_state::TargetingState;
use crate::pathfinding::target::validator_queries::ValidatorQueries;

/// `limit` 0 or less is no limit; `push` 0 is no push.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub damage: i32,
    pub tower_damage: i32,
    pub hit_id: i32,
    pub limit: i32,
    pub own_side: bool,
    pub hits_air: bool,
    pub hits_ground: bool,
    pub split: bool,
    pub push: i32,
    pub push_x: i32,
    pub push_y: i32,
}

impl Area {
    /// The eleven-argument constructor: an area that pushes nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: i32,
        y: i32,
        radius: i32,
        damage: i32,
        tower_damage: i32,
        hit_id: i32,
        limit: i32,
        own_side: bool,
        hits_air: bool,
        hits_ground: bool,
        split: bool,
    ) -> Area {
        Area {
            x,
            y,
            radius,
            damage,
            tower_damage,
            hit_id,
            limit,
            own_side,
            hits_air,
            hits_ground,
            split,
            push: 0,
            push_x: 0,
            push_y: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub in_circle: Vec<EntityRef>,
    pub validated: Vec<EntityRef>,
    pub victims: Vec<EntityRef>,
    pub damaged: Vec<EntityRef>,
    pub pushed: Vec<EntityRef>,
}

/// A second circle every victim must also stand in (`radius` 0 for none), and the ids the chain
/// has hit, which this area adds to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chain {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub hit_ids: Vec<i32>,
}

/// `AreaDamage.Queries`: what the area asks of the battle about a victim.
pub trait Queries<W: ?Sized> {
    fn untouchable(&self, _w: &W, _victim: EntityRef) -> bool {
        false
    }

    /// `damage` is before the victim's own guards and the clamp to zero.
    fn damage(&mut self, w: &mut W, victim: EntityRef, damage: i32, hit_id: i32) -> DamageResult;

    /// Returns true when the victim was pushed.
    fn push(&mut self, _w: &mut W, _victim: EntityRef, _x: i32, _y: i32, _distance: i32) -> bool {
        std::panic::panic_any(crsim_tables::Refusal::new(
            "this area's battle does not push its victims",
        ))
    }
}

/// `damage(owner, entities, area, validatorQueries, queries)`: an ordinary area, no chain.
pub fn damage<W: TargetViews>(
    w: &mut W,
    owner: &TargetingState,
    entities: &[EntityRef],
    area: &Area,
    validator_queries: &impl ValidatorQueries,
    queries: &mut impl Queries<W>,
) -> Outcome {
    damage_chained(w, owner, entities, area, None, validator_queries, queries)
}

/// The overload taking the chain, if any.
pub fn damage_chained<W: TargetViews>(
    w: &mut W,
    owner: &TargetingState,
    entities: &[EntityRef],
    area: &Area,
    mut chain: Option<&mut Chain>,
    validator_queries: &impl ValidatorQueries,
    queries: &mut impl Queries<W>,
) -> Outcome {
    let mut victims: Vec<EntityRef> = Vec::new();
    let mut in_circle: Vec<EntityRef> = Vec::new();
    let mut validated: Vec<EntityRef> = Vec::new();
    let mut tower_slot_taken = false;
    for &entity in entities {
        let accepted = reference_validator::shared_validate(
            owner,
            Some(entity),
            area.own_side,
            false,
            true,
            false,
            w,
            validator_queries,
        );
        // For the report only: the collection below tests the circle after the validator and gates.
        if shape_tests::within_circle_shape(w, entity, area.x, area.y, area.radius) {
            in_circle.push(entity);
            if accepted {
                validated.push(entity);
            }
        }
        if !accepted {
            continue;
        }
        let view = w.view(entity);
        if view.air(w) && !area.hits_air {
            continue;
        }
        if view.ground(w) && !area.hits_ground {
            continue;
        }
        if queries.untouchable(w, entity) {
            continue;
        }
        if !shape_tests::within_circle_shape(w, entity, area.x, area.y, area.radius) {
            continue;
        }
        if let Some(chain) = chain.as_deref_mut() {
            if chain.radius >= 1
                && !shape_tests::within_circle_shape(w, entity, chain.x, chain.y, chain.radius)
            {
                continue;
            }
            let id = w.view(entity).id(w);
            if chain.hit_ids.contains(&id) || pool_partner_hit(w, entities, entity, &chain.hit_ids) {
                continue;
            }
            chain.hit_ids.push(id);
        }
        let tower_flag = w.view(entity).tower_flag(w);
        if tower_flag && tower_slot_taken {
            continue;
        }
        victims.push(entity);
        tower_slot_taken |= tower_flag;
        if area.limit >= 1 && victims.len() as i32 >= area.limit {
            break;
        }
    }

    let mut damage = area.damage;
    let mut tower_damage = area.tower_damage;
    if area.split && !victims.is_empty() {
        let n = victims.len() as i32;
        // Rounded up for a positive amount: the division truncates toward zero.
        damage = (damage + n - 1) / n;
        tower_damage = (tower_damage + n - 1) / n;
    }
    let mut damaged: Vec<EntityRef> = Vec::new();
    let mut pushed: Vec<EntityRef> = Vec::new();
    for &victim in &victims {
        if !w.view(victim).hit_points_present {
            continue;
        }
        let dealt = if w.view(victim).crown_tower_target {
            tower_damage
        } else {
            damage
        };
        if dealt >= 1 {
            queries.damage(w, victim, dealt, area.hit_id);
            damaged.push(victim);
        }
        if area.push >= 1 && queries.push(w, victim, area.push_x, area.push_y, area.push) {
            pushed.push(victim);
        }
    }
    Outcome {
        in_circle,
        validated,
        victims,
        damaged,
        pushed,
    }
}

// Native-derived (2v2 area damage on the king pair).
/// True when the chain already hit another tower-slot entity of `entity`'s team: a 2v2 team's two
/// kings share one pool, so a chain takes the pair once. 1v1 has one such entity per team.
fn pool_partner_hit<W: TargetViews>(w: &W, entities: &[EntityRef], entity: EntityRef, hit_ids: &[i32]) -> bool {
    if !w.view(entity).tower_flag(w) {
        return false;
    }
    let of_team = SpatialIndex::team(w, entity);
    entities.iter().any(|&other| {
        other != entity
            && w.view(other).tower_flag(w)
            && SpatialIndex::team(w, other) == of_team
            && hit_ids.contains(&w.view(other).id(w))
    })
}
