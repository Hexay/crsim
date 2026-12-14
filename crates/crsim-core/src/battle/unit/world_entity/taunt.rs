//! The taunt's and the warp's reference calls, its buff and its
//! event. The reference calls hand `selection` to ReferenceSetter as its SelectionQueries, over the
//! character's or the tower's selection host.

use std::mem;

use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::battle::unit::buff_component;
use crate::battle::unit::character_entity;
use crate::battle::unit::combat_gate::WorldViews;
use crate::battle::unit::tower_entity::TowerSelectionHost;
use crate::battle::unit::world_entity;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::target::reference_setter;
use crate::pathfinding::target::selection_chain::{SelectionChain, SelectionChainHost, SelectionChainQueries};
use crate::pathfinding::target::targeting_config::TargetingConfig;
use crate::pathfinding::target::targeting_outcome::TargetingOutcome;
use crate::pathfinding::target::targeting_state::TargetingState;

/// One reference set on the entity's targeting (not forced, with `suppress`, `skip_recheck`,
/// the selection and its outcome); `fresh` is the taunt drop's own outcome, else the selection's.
struct SetReference {
    reference: Option<EntityRef>,
    suppress_wind_up_reload: bool,
    skip_recheck: bool,
    fresh: bool,
}

impl SetReference {
    /// Answers whether the fresh outcome asks for a resume.
    fn run<W: SelectionChainHost>(&self, t: &mut TargetingState, queries: &mut SelectionChainQueries<'_, W>) -> bool {
        let fresh = self.fresh;
        let mut outcome = if fresh {
            TargetingOutcome { route_preparer: queries.chain.outcome.route_preparer, ..TargetingOutcome::default() }
        } else {
            mem::take(&mut queries.chain.outcome)
        };
        reference_setter::set_reference(
            t,
            self.reference,
            false,
            self.suppress_wind_up_reload,
            self.skip_recheck,
            queries,
            &mut outcome,
        );
        if fresh {
            return outcome.resume_requested;
        }
        queries.chain.outcome = outcome;
        false
    }
}

fn set_reference(w: &mut BattleWorld, me: EntityRef, call: SetReference) -> bool {
    match w.slot(me) {
        Slot::Character(_) => character_entity::with_selection_queries(w, me, |t, q| call.run(t, q)),
        Slot::Tower(_) => with_tower_selection_queries(w, me, |t, q| call.run(t, q)),
        _ => unreachable!("{me:?} is not a world entity"),
    }
}

pub fn selection_validate(w: &mut BattleWorld, me: EntityRef, target: Option<EntityRef>, mode: i32) -> bool {
    match w.slot(me) {
        Slot::Character(_) => character_entity::selection_validate(w, me, target, mode),
        Slot::Tower(_) => with_tower_selection_queries(w, me, |t, q| {
            crate::pathfinding::target::selection_queries::SelectionQueries::validate(q, t, target, mode)
        }),
        _ => unreachable!("{me:?} is not a world entity"),
    }
}

/// The tower's `selection` as queries outside its targeting visit, its targeting and chain taken out
/// of the slot for the span.
fn with_tower_selection_queries<R>(
    w: &mut BattleWorld,
    me: EntityRef,
    f: impl FnOnce(&mut TargetingState, &mut SelectionChainQueries<'_, TowerSelectionHost<'_, '_, '_>>) -> R,
) -> R {
    let setter = w.tower(me).setter.clone();
    let placeholder = TargetingState::new(me, TargetingConfig::default());
    let mut t = mem::replace(&mut w.we_mut(me).targeting, placeholder);
    let mut selection = mem::replace(&mut w.we_mut(me).selection, SelectionChain::new(0));
    let index = w.index.share();
    let r = {
        let mut host = TowerSelectionHost { views: WorldViews::new(w), me, setter: &setter };
        let mut queries = selection.queries(&index, &mut host);
        f(&mut t, &mut queries)
    };
    let entity = w.we_mut(me);
    entity.targeting = t;
    entity.selection = selection;
    r
}

pub fn taunt_reference(w: &mut BattleWorld, me: EntityRef, forced: EntityRef, skip_recheck: bool) {
    let call = SetReference { reference: Some(forced), suppress_wind_up_reload: false, skip_recheck, fresh: false };
    set_reference(w, me, call);
}

pub fn warp_reference(w: &mut BattleWorld, me: EntityRef, keep: Option<EntityRef>) {
    let call = SetReference { reference: keep, suppress_wind_up_reload: false, skip_recheck: false, fresh: false };
    set_reference(w, me, call);
}

pub fn taunt_drop(w: &mut BattleWorld, me: EntityRef, keep_wind_up: bool) {
    let call = SetReference { reference: None, suppress_wind_up_reload: keep_wind_up, skip_recheck: false, fresh: true };
    if set_reference(w, me, call) {
        world_entity::resume_after_drop(w, me);
    }
}

pub fn taunt_buff(w: &mut BattleWorld, me: EntityRef, buff: &str, time_ms: i32, source: EntityRef) {
    let data = w.buff_data(buff);
    let (level, side) = (w.we(source).packed_level, w.we(source).side());
    buff_component::apply_by_own_action(w, me, data, time_ms, level, Some(source), side, None);
}

pub fn taunt_stepped(
    w: &mut BattleWorld,
    me: EntityRef,
    forced: EntityRef,
    duration_ms: i32,
    falloff_ms: i32,
    calls: &[String],
) {
    let (tick, id, forced) = (w.tick(), w.base_id(me), w.base_id(forced));
    w.events.taunt_stepped(tick, id, Some(forced), duration_ms, falloff_ms, calls);
}
