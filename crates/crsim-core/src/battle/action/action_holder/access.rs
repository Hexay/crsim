//! An owner's holder, by the owner's handle (the field each owner kind keeps).

use super::ActionHolder;
use crate::battle::unit::battle_world::{BattleWorld, Slot};
use crate::pathfinding::grid_entities::EntityRef;

/// The owner's holder, None while a lazily made one (world entity, projectile) is not yet made.
pub fn holder(w: &BattleWorld, owner: EntityRef) -> Option<&ActionHolder> {
    match &w.slots[owner.index()] {
        Slot::Tower(t) => t.entity.action_holder.as_ref(),
        Slot::Character(c) => c.entity.action_holder.as_ref(),
        Slot::Projectile(p) => p.action_holder.as_ref(),
        Slot::AreaEffect(a) => Some(&a.action_holder),
        Slot::ActionOwner(a) => Some(&a.action_holder),
    }
}

pub fn owner(w: &BattleWorld, h: EntityRef) -> Option<EntityRef> {
    holder(w, h).and_then(|x| x.owner)
}

/// `actionHolder()`:WorldEntity's and ProjectileEntity's are made on first use, reading the
/// battle's in-pass flag.
pub fn holder_mut(w: &mut BattleWorld, owner: EntityRef) -> &mut ActionHolder {
    let made = || ActionHolder::new(Some(owner), true);
    match &mut w.slots[owner.index()] {
        Slot::Tower(t) => t.entity.action_holder.get_or_insert_with(made),
        Slot::Character(c) => c.entity.action_holder.get_or_insert_with(made),
        Slot::Projectile(p) => p.action_holder.get_or_insert_with(made),
        Slot::AreaEffect(a) => &mut a.action_holder,
        Slot::ActionOwner(a) => &mut a.action_holder,
    }
}
