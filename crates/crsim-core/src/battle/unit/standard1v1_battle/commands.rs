//! The commands' and plays' records, the queued commands' bodies (`StandardCommand`) and the
//! battle's bookkeeping of them.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::battle::action::action_ref::ActionRef;
use crate::battle::battle_command::BattleCommand;
use crate::battle::deploy::card_placement::CardPlacementResult;
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::mirror_item::MirrorItem;
use crate::battle::r#match::variant_item::VariantItem;
use crate::battle::unit::ability_command::Outcome;
use crate::pathfinding::grid_entities::EntityRef;

pub const PLAY_DELAY_TICKS: i32 = 20;
pub const SYMMETRICAL_DEPLOY_SNAP: bool = true;
pub const LANE_BASED_DEPLOY_SEQUENCE: bool = true;
pub(super) const VARIANT_PICK_TICKS: i32 = PLAY_DELAY_TICKS + 2;
pub const PROMISE_TICKS: i32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandKind {
    Card,
    Mirror,
    Variant,
    Ability,
}

/// `Standard1v1Battle.Command`: a command as it was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub name: String,
    pub kind: CommandKind,
    pub given: i32,
    pub tick: i32,
    pub side: i32,
    pub card: Option<String>,
    pub level: i32,
    pub x: i32,
    pub y: i32,
    pub option: i32,
    pub unit: Option<String>,
    pub object_id: i32,
}

/// `Standard1v1Battle.Play`: a play as it ran.
#[derive(Clone, Debug)]
pub struct Play {
    pub name: String,
    pub side: i32,
    pub x: i32,
    pub y: i32,
    pub tick: i32,
    pub result: Option<CardPlacementResult>,
    pub units: Vec<EntityRef>,
    pub match_code: i32,
    pub mirror: Option<MirrorItem>,
    pub variant: Option<VariantItem>,
    pub evolution: Option<EvolutionItem>,
}

/// `Standard1v1Battle.AbilityUse`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbilityUse {
    pub name: String,
    pub side: i32,
    pub unit: String,
    pub tick: i32,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlayKind {
    Card,
    Mirror,
    Variant,
}

/// A QueuedPlay compares by identity (`givenInMirrorsTick`, the mirror source); names are
/// unique per command, so `name` identifies it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct QueuedPlay {
    pub(super) given: i32,
    pub(super) tick: i32,
    pub(super) side: i32,
    pub(super) card: String,
    pub(super) kind: PlayKind,
    pub(super) name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct QueuedAbility {
    pub(super) given: i32,
    pub(super) tick: i32,
    pub(super) side: i32,
    pub(super) unit: Option<String>,
    pub(super) object_id: i32,
    pub(super) name: String,
}

/// Native-derived: what a replayed play's command fixes in its item, where client 17.456 takes it
/// from the command (libg 0x11673dc) and not from its own count or last card. Self-made plays have none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenItem {
    /// The packed item's evolution field.
    pub field: i32,
    /// A Mirror's `fs` row.
    pub repeats: Option<String>,
}

/// The payment a placed play runs: the match's play of the item it carries.
#[derive(Clone, Debug)]
pub(super) enum Pay {
    Item(EvolutionItem),
    Mirror(MirrorItem),
    Variant(VariantItem),
}

/// The body a queued command runs: one variant per command kind.
#[derive(Clone, Debug)]
pub enum StandardCommand {
    /// play(given, tick, card, ...) :975
    Play { given: i32, card: Arc<DeployCard>, level: i32, side: i32, x: i32, y: i32, name: String },
    /// useAbility(tick, side, unit, name) :824
    AbilityByUnit { side: i32, unit: String, name: String },
    /// useAbility(given, tick, side, objectId, name) :884
    AbilityById { side: i32, object_id: i32, name: String },
    /// playMirror(given, tick, ...) :1050
    Mirror { card: String, level: i32, side: i32, x: i32, y: i32, name: String },
    /// playVariant(tick, card, level, ...)'s pick :1384; the option goes to `variant_options`.
    VariantPick { card: String, side: i32, name: String },
    /// playVariant(tick, card, level, ...)'s play :1405, with the picked option.
    VariantPicked { card: String, level: i32, x: i32, y: i32, name: String },
    /// playVariant(given, tick, card, option, ...) :1485
    Variant { card: String, option: i32, level: i32, x: i32, y: i32, name: String },
    /// deploy(tick, data, ...) :2090; the character made as the command was queued.
    Deploy { character: EntityRef },
    /// placeAreaEffect(...) :2121
    PlaceAreaEffect { row: String, level: i32, side: i32, x: i32, y: i32, name: String },
    /// scheduleAction(tick, owner, action) :2175
    ScheduleAction { owner: EntityRef, action: ActionRef },
    /// ct 163, a side's augment selection (augment.rs).
    AugmentSelect { side: i32, index: i32 },
    /// A play of `new_spell`, an augment of `old_spell`, from that card's slot (augment.rs).
    AugmentedPlay { given: i32, swap: (String, String), cost: i32, level: i32, side: i32, x: i32, y: i32, name: String },
}

/// Standard1v1Battle's own bookkeeping of commands and plays.
#[derive(Clone, Debug)]
pub struct PlayBook {
    /// This and `queued_plays`, `plays`: append-only records (withdraw only drops), shared with forks.
    pub commands: Vec<Arc<Command>>,
    pub(super) queued_plays: Vec<Arc<QueuedPlay>>,
    pub(super) queued_abilities: Vec<QueuedAbility>,
    pub(super) queued_by_name: BTreeMap<String, Vec<u64>>,
    pub plays: Vec<Arc<Play>>,
    pub ability_uses: Vec<AbilityUse>,
    pub player_data_picks: Vec<i32>,
    pub player_data_choices: Vec<i32>,
    pub player_words: Option<Vec<i32>>,
    /// `nextOwnCastId`: here because placeAreaEffect's command takes the next one as it runs.
    pub next_own_cast_id: i32,
    /// The option a variant pick shares with its play, by the play's name.
    pub(super) variant_options: BTreeMap<String, i32>,
    /// By the play's name; see `GivenItem`.
    pub(super) given_items: BTreeMap<String, GivenItem>,
}

impl Default for PlayBook {
    fn default() -> Self {
        PlayBook {
            commands: Vec::new(),
            queued_plays: Vec::new(),
            queued_abilities: Vec::new(),
            queued_by_name: BTreeMap::new(),
            plays: Vec::new(),
            ability_uses: Vec::new(),
            player_data_picks: Vec::new(),
            player_data_choices: Vec::new(),
            player_words: None,
            next_own_cast_id: -2,
            variant_options: BTreeMap::new(),
            given_items: BTreeMap::new(),
        }
    }
}

impl PlayBook {
    /// Files `id` under `name` for `withdraw`, first dropping the names none of whose commands still wait
    /// (`withdraw` refuses those either way), so forks don't copy the whole history.
    pub(super) fn note_queued(&mut self, name: &str, id: u64, waiting: &[BattleCommand<StandardCommand>]) {
        self.queued_by_name.retain(|_, ids| ids.iter().any(|id| waiting.iter().any(|c| c.id == *id)));
        self.queued_by_name.entry(name.to_owned()).or_default().push(id);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn given(
        &mut self,
        name: &str,
        kind: CommandKind,
        given: i32,
        tick: i32,
        side: i32,
        card: &str,
        level: i32,
        x: i32,
        y: i32,
        option: i32,
    ) {
        self.commands.push(Arc::new(Command {
            name: name.to_owned(),
            kind,
            given,
            tick,
            side,
            card: Some(card.to_owned()),
            level,
            x,
            y,
            option,
            unit: None,
            object_id: -1,
        }));
    }
}
