//! Client 17.456 ActionUseAbility: a unit casts its own ability for another's cast, as a champion's
//! request does, with no mana.

use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state as states;

use super::request_ability;

pub fn use_ability(w: &mut BattleWorld, me: EntityRef, _instigator: Option<EntityRef>) {
    let c = w.ch(me);
    let name = c.entity.name();
    let Some(ability) = c.entity.data.ability.as_ref() else {
        crate::refuse!("{name} runs ActionUseAbility without an ability, not modelled");
    };
    if ability.champion || ability.mana_cost != 0 || ability.cooldown_ms != 0 || ability.max_charges != 0 {
        crate::refuse!("{name} runs ActionUseAbility on {}, an ability with mana, charges or a cooldown: no native", ability.name);
    }
    if c.clone {
        crate::refuse!("{name} runs ActionUseAbility as a clone: no native");
    }
    if c.deploying() || c.waiting() {
        crate::refuse!("{name} runs ActionUseAbility while deploying: no native");
    }
    if c.ability_pending() || c.entity.view.state == states::CASTING {
        crate::refuse!("{name} runs ActionUseAbility while its ability is already requested or casting: no native");
    }
    request_ability(w, me);
}
