//! A champion slot as an event argument at depth 2: the ChampionController's fields and its
//! ActionInstance's, sorted by name.

use crate::battle::action::action_holder;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_events::values::{b, i, l, s, unit_data_record};
use crate::battle::unit::world_observer::EventValue;
use crate::pathfinding::grid_entities::EntityRef;

use super::{ChampionController, allow_dynamic_reassignments};

/// The slot's object; `holder`/`serial` name its listed instance, whose `finished` and `tags` it
/// carries. `action` is the ChampionAbility at depth 1, its row a class name.
pub fn slot_value(w: &BattleWorld, ctl: &ChampionController, holder: EntityRef, serial: u32) -> EventValue {
    let instance = action_holder::holder(w, holder).and_then(|h| h.instance(serial));
    let (finished, tags) = instance.map_or((false, 0), |x| (x.finished, x.tags));
    let action = EventValue::obj(vec![
        ("allowDynamicReassignments", b(allow_dynamic_reassignments(w, ctl))),
        ("row", s("ActionRow")),
    ]);
    let champion = ctl.champion.as_deref().map_or(EventValue::Null, unit_data_record);
    EventValue::obj(vec![
        ("action", action),
        ("champion", champion),
        ("charges", i(ctl.charges)),
        ("cooldownFullMs", i(ctl.cooldown_full_ms)),
        ("cooldownMs", i(ctl.cooldown_ms)),
        ("deckIndex", i(ctl.deck_index)),
        ("deployIndex", i(ctl.deploy_index)),
        ("finished", b(finished)),
        ("override", i(ctl.r#override)),
        ("paidMana", i(ctl.paid_mana)),
        ("slot", i(ctl.slot)),
        ("state", i(ctl.state)),
        ("tags", l(tags)),
        ("triggerMs", i(ctl.trigger_ms)),
    ])
}
