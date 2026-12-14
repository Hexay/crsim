//! An action whose run hears its side's card deploys and, once their elixir reaches its cost,
//! names its action.

use serde::Serialize;

use crate::battle::action::action_context::ContextRef;
use crate::battle::action::action_instance::ActionInstance;
use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::action_run::Run;
use crate::battle::unit::battle_world::BattleWorld;
use crate::pathfinding::grid_entities::EntityRef;

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "$class",
    rename = "CardDeployListener",
    rename_all = "camelCase"
)]
pub struct CardDeployListener {
    pub row: ActionRow,
    pub card_group: String,
    /// None for no group: every card counts.
    pub playable_cards: Option<Vec<String>>,
    pub heroes: Option<Vec<String>>,
    pub evaluate_deployed_card: bool,
    pub elixir_cost: i32,
    pub on_activate_action: Option<String>,
}

impl CardDeployListener {
    pub fn new(
        row: ActionRow,
        card_group: String,
        playable_cards: Option<Vec<String>>,
        heroes: Option<Vec<String>>,
        evaluate_deployed_card: bool,
        elixir_cost: i32,
        on_activate_action: Option<String>,
    ) -> Self {
        CardDeployListener {
            row,
            card_group,
            playable_cards,
            heroes,
            evaluate_deployed_card,
            elixir_cost,
            on_activate_action,
        }
    }

    pub fn start(
        &self,
        w: &mut BattleWorld,
        me: ActionRef,
        _holder: EntityRef,
        _instigator: Option<EntityRef>,
        _context: Option<ContextRef>,
    ) -> Option<ActionInstance> {
        let run = Run::CardDeployListenerRun(Box::default());
        Some(ActionInstance::new(w, me, run))
    }
}

/// `CardDeployListener.Run`.
#[derive(Clone, Debug, Default)]
pub struct CardDeployListenerRun {
    pub total: i32,
}

impl CardDeployListenerRun {
    pub fn update(&mut self, _w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {}

    #[allow(clippy::too_many_arguments)]
    pub fn hear(
        &mut self,
        action: &CardDeployListener,
        owner_side: i32,
        side: i32,
        deployed: &str,
        played: &str,
        deployed_cost: &mut dyn FnMut() -> i32,
        hero_form: &dyn Fn(&str) -> bool,
    ) -> Option<String> {
        // Gotcha: the owner's player, not team parity (native 2v2).
        if side != owner_side {
            return None;
        }
        let card = if action.evaluate_deployed_card { deployed } else { played };
        if let Some(playable) = &action.playable_cards {
            let list = if hero_form(card) {
                action.heroes.as_ref().expect("NullPointer: no heroes list")
            } else {
                playable
            };
            if !list.iter().any(|c| c == card) {
                return None;
            }
        }
        if self.total >= action.elixir_cost {
            self.total -= action.elixir_cost;
            return action.on_activate_action.clone();
        }
        self.total += deployed_cost();
        None
    }
}
