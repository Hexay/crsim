//! The blowdart dart select's run on its thrower: which dart each hit throws, from the
//! controller run on the target, scheduling one where there is none.

use std::sync::Arc;

use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{self, put_run, take_run};
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Default)]
pub struct BlowdartDartSelectRun {
    /// The BlowdartDartSelect action.
    pub select: ActionRef,
    pub unit: EntityRef,
    /// The holder (owner) that caused the start, or None.
    pub cause: Option<EntityRef>,
}

impl BlowdartDartSelectRun {
    pub fn new(select: ActionRef, unit: EntityRef, cause: Option<EntityRef>) -> Self {
        BlowdartDartSelectRun { select, unit, cause }
    }

    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}

    pub fn select(
        &mut self,
        w: &mut BattleWorld,
        handed: Arc<ProjectileData>,
        target: Option<EntityRef>,
    ) -> Arc<ProjectileData> {
        let tree = w.tree(self.select.tree);
        let Action::BlowdartDartSelect(select) = tree.get(tree.resolve(self.select.id)) else {
            panic!("a BlowdartDartSelect action");
        };
        let Some(target) = target else {
            crate::refuse!(
                "{} picks a dart for a hit with no target, not modelled",
                select.row.name
            );
        };
        let controller_ref = self.select.sibling(select.controller);
        let controller_name = tree.get(select.controller).name().to_owned();
        let serials: Vec<u32> =
            action_holder::holder_mut(w, target).running.iter().map(|i| i.serial).collect();
        let mut controller = None;
        for serial in serials {
            let Some(run) = action_holder::holder_mut(w, target).instance(serial) else {
                continue;
            };
            if !matches!(run.run, Run::BlowdartControllerRun(_)) {
                continue;
            }
            let action = action_instance::action(w, target, serial);
            if w.tree(action.tree).get(action.id).name() == controller_name
                && action_instance::same_run(w, target, serial, self.cause)
            {
                controller = Some(serial);
                break;
            }
        }
        let special = thrown(w.records().projectile(&select.special_projectile));
        let Some(serial) = controller else {
            action_holder::holder_mut(w, self.unit);
            action_holder::schedule_caused(
                w,
                target,
                controller_ref,
                OWN_DELAY,
                false,
                Some(self.unit),
            );
            return special;
        };
        let Some(Run::BlowdartControllerRun(mut found)) = take_run(w, target, serial) else {
            unreachable!("the controller run is listed");
        };
        let picked = if found.next_dart_special(w) { special } else { handed };
        found.count_dart(w);
        put_run(w, target, serial, Run::BlowdartControllerRun(found));
        picked
    }
}
