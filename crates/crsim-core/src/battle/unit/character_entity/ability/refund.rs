//! A paid ability's undelivered cost (unit +0x238, group flag +0x23c; set by libg 0x12ab828 at the cast):
//! RefundUntilGroupDelivered.

use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

use super::super::group::chain_head;

/// libg 0x12ab834 (ActionAbilityDelivered): clears its own cost, and every chain member's group cost.
pub fn ability_delivered(w: &mut BattleWorld, me: EntityRef) {
    clear(w, me);
    let mut member = chain_head(w, me);
    while let Some(m) = member {
        if w.ch(m).group_delivery_pending {
            clear(w, m);
        }
        member = w.ch(m).chain_next;
    }
}

/// libg 0x12a81a0 (from the removal hook 0x12a8168): a group cost passes to the chain head, or to the next
/// member when this unit is the head; a cost with no one to take it is returned.
pub(super) fn settle_on_leaving(w: &mut BattleWorld, me: EntityRef) {
    let cost = w.ch(me).undelivered_cost;
    if cost < 1 {
        return;
    }
    let heir = if w.ch(me).group_delivery_pending {
        chain_head(w, me).and_then(|head| if head == me { w.ch(me).chain_next } else { Some(head) })
    } else {
        None
    };
    clear(w, me);
    match heir {
        Some(heir) => {
            let c = w.ch_mut(heir);
            c.undelivered_cost = cost;
            c.group_delivery_pending = true;
        }
        None => w.undelivered_cost_returned(me, cost),
    }
}

fn clear(w: &mut BattleWorld, me: EntityRef) {
    let c = w.ch_mut(me);
    c.undelivered_cost = 0;
    c.group_delivery_pending = false;
}
