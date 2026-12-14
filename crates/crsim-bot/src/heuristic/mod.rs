//! Rule-based policy: defend → value spell → support our push → start a push → don't leak.
//! Each rule added after v0 sits behind a `Knobs` flag so the arena can measure it against `h0` (all off).
mod attack;
mod defend;
mod spells;

use std::collections::HashMap;
use std::sync::Arc;

use crate::belief::{self, Info};
use crate::deckinfo::{self, DeckInfo};
use crate::game::{Deploy, Game, TICKS_PER_SECOND};
use crate::perception::{self, Unit};
use crate::policy::Policy;
use crate::roles::{CardInfo, Kind};

const THINK_TICKS: i32 = 5;
const AFTER_PLAY_TICKS: i32 = 10;
/// Double elixir starts two minutes in.
const DOUBLE_ELIXIR_TICK: i32 = 120 * TICKS_PER_SECOND;

#[derive(Clone, Copy, Debug, Default)]
pub struct Knobs {
    /// Back Giant only at 9+ or with a 2+ lead into ≤1 counter; bridge Giant in double elixir or vs a broke opponent.
    pub push_gate: bool,
    /// Opponent broke with a heavy unit committed → win condition at the opposite bridge.
    pub punish: bool,
    /// Spells scored by elixir killed, cast when they pay for themselves.
    pub elixir_spells: bool,
    /// Keep the cheapest spell for swarms while the opponent holds a swarm card.
    pub hold_small_spell: bool,
    /// Spend at LEAK_ELIXIR − 1: a play's cost comes off only when it runs, PLAY_DELAY later, so waiting for a
    /// full bar leaks that whole delay.
    pub early_spend: bool,
}

impl Knobs {
    pub fn none() -> Self {
        Knobs::default()
    }

    pub fn all() -> Self {
        Knobs { push_gate: true, punish: true, elixir_spells: true, hold_small_spell: true, early_spend: true }
    }

    /// Comma-separated knob names, each turned on.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut k = Knobs::none();
        for name in spec.split(',').filter(|s| !s.is_empty()) {
            let flag = match name {
                "push_gate" => &mut k.push_gate,
                "punish" => &mut k.punish,
                "elixir_spells" => &mut k.elixir_spells,
                "hold_small_spell" => &mut k.hold_small_spell,
                "early_spend" => &mut k.early_spend,
                other => return Err(format!("unknown knob {other}")),
            };
            *flag = true;
        }
        Ok(k)
    }
}

pub struct Heuristic {
    knobs: Knobs,
    info: Info,
    next_tick: i32,
    deck: Option<Arc<DeckInfo>>,
}

impl Heuristic {
    pub fn new(knobs: Knobs, info: Info) -> Self {
        Heuristic { knobs, info, next_tick: 0, deck: None }
    }

    /// Starts from a shared deck cache (a planner decision's), rebuilt only if the decks differ.
    pub fn with_deck(mut self, deck: Arc<DeckInfo>) -> Self {
        self.deck = Some(deck);
        self
    }

    /// Starts the post-play pause as if this policy had just played at `tick`.
    pub fn after_play(&mut self, tick: i32) {
        self.next_tick = tick + AFTER_PLAY_TICKS;
    }

    /// Undoes the post-play pause of a proposal that was not played (the planner held): think again as usual.
    pub fn not_played(&mut self, tick: i32) {
        self.next_tick = tick + THINK_TICKS;
    }
}

impl Policy for Heuristic {
    fn act(&mut self, game: &Game, side: i32) -> Option<Deploy> {
        let tick = game.tick();
        if tick < self.next_tick {
            return None;
        }
        self.next_tick = tick + THINK_TICKS;
        let deck = deckinfo::current(&mut self.deck, game);
        let ctx = Ctx::new(game, side, self.knobs, self.info, &deck);
        let deploy = defend::defend(&ctx)
            .or_else(|| spells::value_spell(&ctx))
            .or_else(|| attack::support(&ctx))
            .or_else(|| attack::push(&ctx))
            .or_else(|| attack::spend(&ctx))?;
        self.after_play(tick);
        Some(deploy)
    }
}

pub(crate) struct Ctx<'a> {
    game: &'a Game,
    side: i32,
    knobs: Knobs,
    width: i32,
    half: i32,
    units: Vec<Unit>,
    hand: Vec<CardInfo>,
    /// The opponent's hand cards we know of; `opp_unknown` more slots hold cards we haven't seen.
    opp_hand: Vec<CardInfo>,
    opp_unknown: usize,
    elixir: i32,
    opp_elixir: i32,
    /// Milli-elixir per unit name (perception::unit_values); None without the elixir_spells knob.
    values: Option<&'a HashMap<String, i64>>,
}

impl<'a> Ctx<'a> {
    fn new(game: &'a Game, side: i32, knobs: Knobs, info: Info, deck: &'a DeckInfo) -> Self {
        let (width, height) = game.arena_size();
        let (opp_hand, opp_unknown) = match info {
            Info::Perfect => (deck.hand(game, 1 - side), 0),
            Info::Revealed => {
                let (known, unknown) = belief::known_hand(game, 1 - side);
                (known.into_iter().filter_map(|i| deck.card(1 - side, i, -1)).collect(), unknown)
            }
        };
        Ctx {
            opp_hand,
            opp_unknown,
            game,
            side,
            knobs,
            width,
            half: height / 2,
            units: perception::units(game),
            hand: deck.hand(game, side),
            elixir: game.free_elixir(side),
            opp_elixir: game.free_elixir(1 - side),
            values: knobs.elixir_spells.then_some(&deck.values),
        }
    }

    fn double_elixir(&self) -> bool {
        self.game.tick() >= DOUBLE_ELIXIR_TICK
    }

    /// Depth from our baseline.
    fn own_y(&self, y: i32) -> i32 {
        self.game.mirror_y(self.side, y)
    }

    /// A deploy at own-frame depth `own_y`; troops are kept on our half.
    fn at(&self, card: &CardInfo, x: i32, own_y: i32) -> Deploy {
        let own_y = if matches!(card.kind, Kind::Spell { .. }) { own_y } else { own_y.clamp(500, self.half - 500) };
        Deploy { slot: card.slot, x: x.clamp(500, self.width - 500), y: self.game.mirror_y(self.side, own_y) }
    }

    fn enemies(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(move |u| u.side != self.side)
    }

    fn ours(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(move |u| u.side == self.side)
    }

    fn affordable(&self) -> impl Iterator<Item = &CardInfo> {
        self.hand.iter().filter(move |c| c.cost <= self.elixir)
    }

    fn value(&self, unit: &Unit) -> i64 {
        self.values.map_or(perception::value_of(&HashMap::new(), unit), |v| perception::value_of(v, unit))
    }

    /// The lane x of the enemy princess tower that is weaker (a fallen one counts as 0 hp).
    fn weak_lane(&self) -> i32 {
        let mut lanes = [(self.width / 2 - 5500, 0), (self.width / 2 + 5500, 0)];
        for t in self.game.towers().iter().filter(|t| t.side != self.side && !t.king) {
            let lane = usize::from(t.x > self.width / 2);
            lanes[lane] = (t.x, t.hp);
        }
        if lanes[0].1 <= lanes[1].1 { lanes[0].0 } else { lanes[1].0 }
    }

    fn lane_of(&self, x: i32) -> bool {
        x > self.width / 2
    }
}

