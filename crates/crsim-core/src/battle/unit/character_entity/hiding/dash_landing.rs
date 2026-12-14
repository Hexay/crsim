//! Dropping the reference on a hit, resume and the dash's
//! landing, over the target views' host.

use crate::battle::action::action_holder;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity::{
    self as ce, DASH_HIT_EXTENSION, LANDING_HOLD_START_MS, MovementRequestsHost, TARGETING_SLOT,
};
use crate::battle::unit::entity_deaths;
use crate::battle::unit::world_entity;
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid::{cell_tests, relocation};
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::r#move::movement_requests::MovementRequests;
use crate::pathfinding::r#move::movement_state::MovementState;
use crate::pathfinding::state::resume_helper;
use crate::pathfinding::target::reference_validator;
use crate::pathfinding::target::target_view::{TargetView, TargetViews};
use crate::pathfinding::target::targeting_outcome::TargetingOutcome;
use crate::pathfinding::target::targeting_state::TargetingState;
use crate::pathfinding::target::validator_queries::StandardValidatorQueries;
use crate::pathfinding::target::{range_test, targeting_visit};

/// The world as the target views a grid call over the unit's held-out targeting reads.
/// `prepare_route` is the setter's, over a copy of the held state.
struct ViewsHost<'a> {
    w: &'a mut BattleWorld,
    me: EntityRef,
}

impl GridEntities for ViewsHost<'_> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.w.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.w.grid_mut(entity)
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.w.beside_building_answer(entity)
    }
}

impl TargetViews for ViewsHost<'_> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        &self.w.we(entity).target_view
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        &mut self.w.we_mut(entity).target_view
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        self.w.as_ch(entity).is_none() || ce::accepts(self.w, entity, asker, area_query)
    }

    /// The targeting's reference listener (`world_entity::reference_stored`), on the slot's copy.
    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        crate::battle::unit::world_entity::reference_stored(self.w, t.owner, reference);
    }

    fn prepare_route(&mut self, t: &TargetingState) {
        let mut held = t.clone();
        ce::prepare_route_held(self.w, self.me, None, Some(&mut held));
    }
}

/// The reference before the drop.
pub fn drop_reference_on_hit(w: &mut BattleWorld, me: EntityRef) -> Option<EntityRef> {
    let mut t = w.ch(me).entity.targeting.clone();
    let put = t.clone();
    ce::swap_with_slot(w, me, None, Some(&mut t), None);
    let before = t.reference;
    let mut outcome = TargetingOutcome { route_preparer: true, ..TargetingOutcome::default() };
    targeting_visit::clear_reference(&mut t, &mut ViewsHost { w, me }, &mut outcome);
    ce::swap_with_slot(w, me, None, Some(&mut t), None);
    // What a listener wrote to the slot's copy meanwhile goes to the live state (combat_gate.rs).
    w.ch_mut(me).entity.targeting.merge_writes(&put, &t);
    if outcome.resume_requested {
        ce::resume_after_drop(w, me);
    }
    before
}

pub fn resume(w: &mut BattleWorld, me: EntityRef) {
    let config = ce::unit_ref(w, me).state_config.clone();
    let queries = w.ch_mut(me).state_queries();
    ce::with_setter(w, me, None, None, |w, setter, host| {
        let mut bound = setter.with_host(host);
        resume_helper::resume(w, me, &config, &queries, &mut Vec::new(), &mut bound);
    });
}

pub fn land_dash(w: &mut BattleWorld, me: EntityRef) {
    let data = w.ch(me).entity.data.clone();
    let packed = w.ch(me).entity.packed_level;
    let mut damage = level_scaling::scale(
        &ScalingGlobals::standard(),
        data.dash_damage,
        packed,
        ScalingMode::CardDamage,
        Some(&data.rarity),
    );
    let hit_id = w.next_hit_id();
    damage = world_entity::listened_damage(w, me, damage, hit_id);
    let mut hit = None;
    let area = data.dash_radius >= 1;
    if area {
        entity_deaths::dash_landing_area(w, me, damage, hit_id);
    } else {
        let c = w.ch(me);
        let t = c.entity.targeting.clone();
        let reference = if c.entity.base.is_active(TARGETING_SLOT) { t.reference } else { None };
        let landed = reference.filter(|&reference| {
            let views = ViewsHost { w: &mut *w, me };
            reference_validator::shared_validate(
                &t,
                Some(reference),
                false,
                data.target_only_buildings,
                false,
                false,
                &views,
                &StandardValidatorQueries,
            ) && range_test::reference_in_range(&t, reference, DASH_HIT_EXTENSION, &*views.w)
        });
        if let Some(reference) = landed {
            if data.may_buff_on_damage() {
                crate::refuse!(
                    "{} landed its dash's hit with a buff on damage, whose drain for a dash's hit no run holds",
                    w.ch(me).entity.name()
                );
            }
            hit = w.known.get(&reference).copied();
            let (dir_x, dir_y) = (w.ch(me).entity.view.dir_x, w.ch(me).entity.view.dir_y);
            w.hits.deal_direct_hit(Some(me), reference, damage, dir_x, dir_y);
            let t = &mut w.ch_mut(me).entity.targeting;
            t.clear_attack();
            t.load_timer_ms = data.load_time_ms;
        }
        let (x, y) = (w.ch(me).entity.view.x, w.ch(me).entity.view.y);
        if (cell_tests::cell_blocked(&w.grid, x, y) & 1) != 0 {
            let grid = &w.grid;
            let packed =
                relocation::relocate(grid.width, grid.height, x, y, -1, |c, r| grid.water(c, r));
            let v = &mut w.ch_mut(me).entity.view;
            v.x = relocation::unpack_x(packed);
            v.y = relocation::unpack_y(packed);
            v.z = 0;
        }
    }
    action_holder::holder_mut(w, me);
    action_holder::attack_ended(w, me);
    if data.dash_landing_time_ms < 1 {
        let mut m = MovementState::new();
        ce::swap_with_slot(w, me, Some(&mut m), None, None);
        MovementRequestsHost { me }.request_state(w, &mut m, grid_entity_state::MOVING);
        ce::swap_with_slot(w, me, Some(&mut m), None, None);
    } else if w.ch(me).entity.view.block_countdown_ms == 0 {
        w.ch_mut(me).entity.view.block_countdown_ms = LANDING_HOLD_START_MS;
    }
    let hit_id = hit.map(|h| w.base_id(h));
    let id = w.base_id(me);
    let shown = if hit.is_some() || area { damage } else { 0 };
    w.events.dash_landed(w.tick, id, hit_id, shown, area);
}
