//! Search planner: the heuristic picks when and which card; the planner picks where, or holds.
//! Candidates are forked and rolled forward with the heuristic playing us and the heuristic or the replay-learned
//! opponent model (`opp_tables`) playing them, in two phases (all candidates short, the best few long), and scored
//! by `eval::score` against a hold rollout.

use std::sync::Arc;

use crate::belief::{self, Info};
use crate::deckinfo::DeckInfo;
use crate::eval;
use crate::rng::Rng;
use crate::game::{Deploy, Game};
use crate::heuristic::{Heuristic, Knobs};
use crate::oppmodel::policy::TablePolicy;
use crate::oppmodel::tables::CountTables;
use crate::perception;
use crate::policy::{Policy, play_tick};
use crate::roles::{self, Kind};

#[derive(Clone, Copy, Debug)]
pub struct PlanConfig {
    pub short_ticks: i32,
    pub long_ticks: i32,
    pub finalists: usize,
    /// Grid step over our half, world units.
    pub grid: i32,
    /// Milli-towers the best candidate must beat hold by at 0 elixir; tapers linearly to 0 at 10.
    pub margin: i64,
    /// The heuristic both sides run inside rollouts.
    pub rollout: Knobs,
    /// eval::score's milli-towers per leaked elixir.
    pub waste: i64,
    /// After a hold, ask the heuristic again in THINK_TICKS rather than its post-play pause.
    pub rethink: bool,
    /// At this much free elixir or more, hold is no candidate (11 = never capped).
    pub hold_cap: i32,
    /// The opponent in rollouts is the count-table model (needs `Planner::with_model`), not the heuristic.
    pub opp_tables: bool,
}

impl Default for PlanConfig {
    fn default() -> Self {
        PlanConfig {
            short_ticks: 80,
            long_ticks: 240,
            finalists: 12,
            grid: 1500,
            margin: 60,
            rollout: Knobs::all(),
            waste: eval::WASTE_PER_ELIXIR,
            rethink: true,
            hold_cap: 8,
            opp_tables: false,
        }
    }
}

impl PlanConfig {
    /// The default with `key=value,...` overrides (short, long, finalists, grid, margin, waste, rethink=0|1, hold_cap,
    /// opp_tables=0|1; early=0|1 for the rollout heuristic's early_spend knob).
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut c = PlanConfig::default();
        for pair in spec.split(',').filter(|s| !s.is_empty()) {
            let (key, value) = pair.split_once('=').ok_or_else(|| format!("{pair}: want key=value"))?;
            let v: i64 = value.parse().map_err(|e| format!("{pair}: {e}"))?;
            match key {
                "short" => c.short_ticks = v as i32,
                "long" => c.long_ticks = v as i32,
                "finalists" => c.finalists = v as usize,
                "grid" => c.grid = v as i32,
                "margin" => c.margin = v,
                "waste" => c.waste = v,
                "early" => c.rollout.early_spend = v != 0,
                "rethink" => c.rethink = v != 0,
                "hold_cap" => c.hold_cap = v as i32,
                "opp_tables" => c.opp_tables = v != 0,
                other => return Err(format!("unknown planner setting {other}")),
            }
        }
        Ok(c)
    }
}

pub struct Planner {
    base: Heuristic,
    cfg: PlanConfig,
    info: Info,
    rng: Rng,
    model: Option<Arc<CountTables>>,
}

impl Planner {
    pub fn new(base: Knobs, cfg: PlanConfig, info: Info, seed: u64) -> Self {
        Planner { base: Heuristic::new(base, info), cfg, info, rng: Rng::new(seed), model: None }
    }

    /// The opponent model rollouts use when `cfg.opp_tables` is set.
    pub fn with_model(mut self, model: Arc<CountTables>) -> Self {
        self.model = Some(model);
        self
    }

    /// Searches `given` (e.g. a policy net's top plays, best first) and hold, instead of the heuristic's proposal
    /// and its grid; the heuristic still plays both sides inside rollouts.
    pub fn choose_from(&mut self, game: &Game, side: i32, given: &[Deploy]) -> Option<Deploy> {
        let first = *given.first()?;
        let mut cands: Vec<Option<Deploy>> = vec![None];
        cands.extend(given.iter().copied().map(Some));
        let world = self.world(game, side);
        let opp = self.model.as_ref().filter(|_| self.cfg.opp_tables);
        choose_among(&world, side, first, cands, &self.cfg, opp)
    }

    /// Search one determinization: the opponent's unseen cards sampled, the same world for every candidate.
    fn world(&mut self, game: &Game, side: i32) -> Game {
        let mut world = game.clone();
        if self.info != Info::Perfect {
            belief::determinize(&mut world, 1 - side, &mut self.rng);
        }
        world
    }
}

impl Policy for Planner {
    fn act(&mut self, game: &Game, side: i32) -> Option<Deploy> {
        let proposal = self.base.act(game, side)?;
        let world = self.world(game, side);
        let opp = self.model.as_ref().filter(|_| self.cfg.opp_tables);
        let chosen = choose_among(&world, side, proposal, candidates(&world, side, proposal, &self.cfg), &self.cfg, opp);
        if chosen.is_none() && self.cfg.rethink {
            self.base.not_played(game.tick());
        }
        chosen
    }
}

/// `cands` scored short, the best `finalists` (plus hold and `proposal`) long; hold wins unless beaten by the margin.
fn choose_among(
    game: &Game,
    side: i32,
    proposal: Deploy,
    cands: Vec<Option<Deploy>>,
    cfg: &PlanConfig,
    opp: Option<&Arc<CountTables>>,
) -> Option<Deploy> {
    let deck = Arc::new(DeckInfo::of(game));
    // A hold rollout plays for us on the heuristic's next think, so it never shows the leak a real hold causes.
    let may_hold = game.free_elixir(side) < cfg.hold_cap;
    let mut scored: Vec<(i64, Option<Deploy>)> = cands
        .into_iter()
        .filter(|c| may_hold || c.is_some())
        .map(|c| (rollout(game, side, c, cfg.short_ticks, cfg, &deck, opp), c))
        .collect();
    scored.sort_by_key(|(s, _)| -s);
    let mut finalists: Vec<Option<Deploy>> = scored.iter().take(cfg.finalists).map(|(_, c)| *c).collect();
    for keep in [None, Some(proposal)] {
        if (may_hold || keep.is_some()) && !finalists.contains(&keep) {
            finalists.push(keep);
        }
    }
    let mut best: Option<(i64, Option<Deploy>)> = None;
    let mut hold = 0;
    for c in finalists {
        let s = rollout(game, side, c, cfg.long_ticks, cfg, &deck, opp);
        if c.is_none() {
            hold = s;
        }
        if best.is_none_or(|(b, _)| s > b) {
            best = Some((s, c));
        }
    }
    let (score, pick) = best?;
    if !may_hold {
        return pick;
    }
    let margin = cfg.margin * (10 - game.free_elixir(side)).max(0) as i64 / 10;
    if score - hold < margin { None } else { pick }
}

/// Hold, the heuristic's own deploy, and the proposal's card on a grid: our half for troops,
/// enemy units and towers for spells.
fn candidates(game: &Game, side: i32, proposal: Deploy, cfg: &PlanConfig) -> Vec<Option<Deploy>> {
    let mut out = vec![None, Some(proposal)];
    let card = roles::hand(game, side).into_iter().find(|c| c.slot == proposal.slot);
    let Some(card) = card else { return out };
    let (width, height) = game.arena_size();
    let at = |x: i32, y: i32| Some(Deploy { slot: proposal.slot, x, y });
    match card.kind {
        Kind::Spell { .. } => {
            for u in perception::units(game).iter().filter(|u| u.side != side) {
                out.push(at(u.x, u.y));
            }
            for t in game.towers().iter().filter(|t| t.side != side && t.hp > 0) {
                out.push(at(t.x, t.y));
            }
        }
        Kind::Troop { .. } => {
            for own_y in (cfg.grid / 2..height / 2).step_by(cfg.grid as usize) {
                for x in (cfg.grid / 2..width).step_by(cfg.grid as usize) {
                    out.push(at(x, game.mirror_y(side, own_y)));
                }
            }
        }
    }
    out
}

fn rollout(
    game: &Game,
    side: i32,
    candidate: Option<Deploy>,
    ticks: i32,
    cfg: &PlanConfig,
    deck: &Arc<DeckInfo>,
    opp: Option<&Arc<CountTables>>,
) -> i64 {
    let mut g = game.clone();
    // Inside a rollout the world is the planner's imagination, so both sides see it whole.
    let mut ours = Heuristic::new(cfg.rollout, Info::Perfect).with_deck(deck.clone());
    // Seeded by the tick so every candidate of one decision meets the same opponent draws.
    let mut theirs: Box<dyn Policy> = match opp {
        Some(m) => Box::new(TablePolicy::new(m.clone(), g.tick() as u64).with_deck(deck.clone())),
        None => Box::new(Heuristic::new(cfg.rollout, Info::Perfect).with_deck(deck.clone())),
    };
    if let Some(d) = candidate {
        g.deploy(side, d);
        ours.after_play(g.tick());
    }
    let end = g.tick() + ticks;
    while g.tick() < end && !g.is_over() {
        let policies: [&mut dyn Policy; 2] =
            if side == 0 { [&mut ours, theirs.as_mut()] } else { [theirs.as_mut(), &mut ours] };
        play_tick(&mut g, policies, |_, _| {});
    }
    eval::score(&mut g, side, &deck.values, cfg.waste)
}
