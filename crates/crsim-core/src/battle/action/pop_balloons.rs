//! An action whose run counts balloons down, each re-trigger dropping a container.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_holder;
use crate::battle::action::action_instance::{self as instance, ActionInstance};
use crate::battle::action::action_owner;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::{Action, ActionTree};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "PopBalloons", rename_all = "camelCase")]
pub struct PopBalloons {
    pub containers: Vec<String>,
    pub double_container: Option<String>,
    pub total_balloons: i32,
    pub offsets_x: Vec<i32>,
    pub offsets_y: Vec<i32>,
    pub row: ActionRow,
}

impl PopBalloons {
    /// A row with no containers.
    pub fn new(row: ActionRow) -> Self {
        PopBalloons::with_containers(row, Vec::new(), None, 0, Vec::new(), Vec::new())
            .expect("zero balloons never index the lists")
    }

    pub fn with_containers(
        row: ActionRow,
        containers: Vec<String>,
        double_container: Option<String>,
        total_balloons: i32,
        offsets_x: Vec<i32>,
        offsets_y: Vec<i32>,
    ) -> Built<Self> {
        let n = containers.len();
        if row.singleton
            && total_balloons > 0
            && (total_balloons as usize > n || offsets_x.len() < n || offsets_y.len() < n)
        {
            return Err(Failure::unsupported(format!(
                "{} has {} balloons for {} containers and {} / {} offsets, whose index would fall \
                 outside the lists; not modelled",
                row.name,
                total_balloons,
                n,
                offsets_x.len(),
                offsets_y.len()
            )));
        }
        Ok(PopBalloons {
            containers,
            double_container,
            total_balloons,
            offsets_x,
            offsets_y,
            row,
        })
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = PopBalloonsRun {
            left: self.total_balloons,
        };
        Some(ActionInstance::new(w, me, Run::PopBalloonsRun(Box::new(run))))
    }
}

/// The anonymous ActionInstance of `start` :117; its action (the instance's) is the PopBalloons
/// whose containers it drops.
#[derive(Clone, Debug, Default)]
pub struct PopBalloonsRun {
    pub left: i32,
}

impl PopBalloonsRun {
    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}

    pub fn retrigger(
        &mut self,
        w: &mut BattleWorld,
        holder: EntityRef,
        serial: u32,
        _instigator: Option<EntityRef>,
    ) {
        let owner = action_holder::owner(w, holder).expect("a PopBalloons' holder has an owner");
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let a = row(&tree, me);
        if action_owner::action_alive(w, owner) {
            if self.left <= 0 {
                crate::refuse!(
                    "{} is re-triggered with no balloon left while its owner lives, which drops \
                     the last container again; not modelled",
                    a.row.name
                );
            }
            self.drop(w, holder, serial, owner);
            return;
        }
        if self.left >= 2
            && let Some(double_container) = &a.double_container
        {
            crate::refuse!(
                "{} is re-triggered with {} balloons left as its owner is dead, which drops the \
                 double container {}; not modelled",
                a.row.name,
                self.left,
                double_container
            );
        }
        let mut rounds = self.left;
        while rounds > 0 {
            self.drop(w, holder, serial, owner);
            rounds -= 1;
        }
    }

    pub fn drop(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32, owner: EntityRef) {
        let me = instance::action(w, holder, serial);
        let tree = w.tree(me.tree);
        let a = row(&tree, me);
        let index = a.containers.len() as i32 - self.left;
        let i = usize::try_from(index)
            .unwrap_or_else(|_| panic!("Index {index} out of bounds for length {}", a.containers.len()));
        action_owner::drop_container(w, owner, me, &a.containers[i], a.offsets_x[i], a.offsets_y[i]);
        self.left -= 1;
    }
}

fn row(tree: &ActionTree, me: ActionRef) -> &PopBalloons {
    let Action::PopBalloons(a) = tree.get(me.id) else {
        unreachable!("a PopBalloons run's action is a PopBalloons")
    };
    a
}
