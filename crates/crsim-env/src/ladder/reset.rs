//! Starting an episode: fresh on two decks and setups, or on a replay's setup; what both clear;
//! and ending one on a fault (BufferedEnv.fail).

use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::scenario_plan::ScenarioPlan;
use crsim_core::battle::unit::player_commands::PlayerCommands;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;
use crsim_core::battle::r#match::match_side::MatchSide;

use super::LadderEnv;
use crate::config::SideSetup;
use crate::fault::{EnvFault, built, core, env_error};
use crate::out::Out;
use crate::schema;

/// One reset's arguments, side 0's then side 1's.
#[derive(Clone, Debug, Default)]
pub struct ResetArgs {
    pub seed: i32,
    pub decks: [Vec<String>; 2],
    pub slots: [Vec<i32>; 2],
    pub setups: [Option<SideSetup>; 2],
}

impl ResetArgs {
    /// Empty slot flags play every card plain; any other length or flag is refused (`checkSlotFlags`).
    pub fn with_slot_flags(&self) -> Result<ResetArgs, String> {
        let mut args = self.clone();
        for slots in &mut args.slots {
            if slots.is_empty() {
                *slots = vec![0; schema::DECK_SIZE as usize];
            }
            super::check_slot_flags(slots)?;
        }
        Ok(args)
    }
}

impl LadderEnv {
    /// `reset(seed, deck0, deck1, slots0, slots1, setup0, setup1)`; an argument the checks refuse is `Err`.
    pub fn reset(&mut self, out: &mut Out<'_>, args: &ResetArgs) -> Result<(), String> {
        let args = &args.with_slot_flags()?;
        for side in 0..2 {
            self.check_setup(&args.decks[side], args.setups[side].as_ref())?;
        }
        let config = &self.shared.config;
        let sides = [0, 1].map(|s| args.setups[s].clone().unwrap_or_else(|| SideSetup::standard(config)));
        let levels = if args.setups.iter().all(Option::is_none) {
            None
        } else {
            Some([sides[0].card_levels.clone(), sides[1].card_levels.clone()])
        };
        let groups = [self.spawn_group(&sides[0].towers)?, self.spawn_group(&sides[1].towers)?];
        self.begin(out, args.seed, &args.decks, &args.slots, levels);
        self.replay_arenas = None;
        self.replay_setup = false;
        self.setups = args.setups.clone();
        let tables = self.shared.tables.clone();
        let towers = [sides[0].battle_towers(groups[0].clone()), sides[1].battle_towers(groups[1].clone())];
        let standard = core(|| {
            let mut standard = built(Standard1v1Battle::new(&tables, &towers, true));
            standard.world.seed(args.seed);
            // Each player's data is handed over before the decks are dealt: one choice each.
            standard.add_player_data(1);
            standard.add_player_data(1);
            built(standard.start_ladder_match_slotted(&args.decks, [0, 0], &args.slots));
            standard
        });
        self.commands = PlayerCommands::new(&standard);
        self.standard = Some(standard);
        self.observe_start(out);
        Ok(())
    }

    /// `resetReplay(plan)`: the battle built on the replay's setup, none of its commands given.
    pub fn reset_replay(&mut self, out: &mut Out<'_>, plan: &ScenarioPlan) {
        let raised = plan.raised_deck_levels();
        let decks = [plan.decks[0].clone(), plan.decks[1].clone()];
        let slots = [plan.slot_flags[0].clone(), plan.slot_flags[1].clone()];
        self.begin(out, plan.seed, &decks, &slots, Some([raised[0].clone(), raised[1].clone()]));
        self.replay_arenas = Some(plan.arenas.clone());
        self.replay_setup = true;
        self.setups = Default::default();
        let mut setup = plan.clone();
        setup.plays = Vec::new();
        setup.abilities = Vec::new();
        setup.hidden_side = ScenarioPlan::NONE_HIDDEN;
        let tables = self.shared.tables.clone();
        let standard = core(|| built(replay_battle::build(&tables, &setup)));
        self.commands = PlayerCommands::new(&standard);
        self.standard = Some(standard);
        self.observe_start(out);
    }

    /// `fail(thrown)`: the episode ends on the fault, its buffers cleared but for wait and the info.
    pub fn fail(&mut self, out: &mut Out<'_>, fault: EnvFault) {
        let code = fault.kind.code();
        let tick = fault.tick;
        self.fault = Some(fault);
        self.done = true;
        out.clear();
        for seat in 0..2 {
            out.mask(seat)[schema::WAIT as usize] = 1;
        }
        out.info[schema::I_TICK] = tick.max(0);
        out.info[schema::I_EPISODE_STEP] = self.episode_step;
        out.info[schema::I_WINNER] = schema::WINNER_NONE;
        out.info[schema::I_FAULT] = code;
        out.info[schema::I_TRUNCATED] = 1;
    }

    /// The tick a fault is stamped with: -1 before a battle stands.
    pub fn fault_tick(&self) -> i32 {
        self.standard.as_ref().map_or(-1, |s| s.battle.tick())
    }

    fn begin(
        &mut self,
        out: &mut Out<'_>,
        seed: i32,
        decks: &[Vec<String>; 2],
        slots: &[Vec<i32>; 2],
        levels: Option<[Vec<i32>; 2]>,
    ) {
        self.fault = None;
        self.seed = seed;
        self.decks = decks.clone();
        self.slots = slots.clone();
        self.deck_levels = levels;
        self.action_log.clear();
        self.standard = None;
        self.commands = PlayerCommands::default();
        self.given_cards.clear();
        self.given_at.clear();
        self.waiting.clear();
        self.ability_waiting.clear();
        self.seen.clear();
        for side in 0..2 {
            self.enemy_seen[side].clear();
            self.plays_placed[side].clear();
            self.plays_open[side].clear();
            self.plays_now[side].clear();
            self.evolution_seen[side].clear();
        }
        self.aim_hidden.clear();
        self.ability_ran.clear();
        self.bars.clear();
        self.placed_count = [0; 2];
        self.plays_tracked = 0;
        self.ability_uses_counted = 0;
        // No row of the last episode is the previous observation of this one's first.
        self.observation += 2;
        self.seat_ids.clear();
        for seat in 0..2 {
            self.field_seen[seat].clear();
            self.landing_seen[seat].clear();
            self.ability_units[seat] = [None; schema::len::ABILITY_SLOTS];
            self.ability_champions[seat] = Default::default();
            self.ability_indices[seat] = [-1; schema::len::ABILITY_SLOTS];
        }
        self.last_refusal = [0; 2];
        self.last_run_refusal = [0; 2];
        self.last_ability_run_refusal = [0; 2];
        self.illegal_now = [0; 2];
        self.illegal_total = [0; 2];
        self.not_modelled = 0;
        self.withdrawn = 0;
        self.first_side = 0;
        self.plays_seen = 0;
        self.ability_uses_seen = 0;
        self.episode_step = 0;
        self.done = false;
        self.truncated = false;
        out.clear();
    }

    fn observe_start(&mut self, out: &mut Out<'_>) {
        self.remember_towers();
        let ladder = self.ladder();
        // Both sides start at the game mode's starting elixir, which every player knows.
        let start = ladder.timeline.row().starting_elixir * MatchSide::SCALE;
        self.max_elixir = ladder.max_mana();
        self.elixir_counts[0].start(start);
        self.elixir_counts[1].start(start);
        let standard = self.standard.as_mut().expect("a battle");
        standard.world.events.clear_shown_gains();
        self.bars.watch(&standard.world);
        self.observe(out);
    }

    fn remember_towers(&mut self) {
        let standard = self.standard.as_mut().expect("a battle");
        let kings = [0, 1].map(|side| standard.world.king_tower(side).expect("a king tower"));
        let w = &standard.world;
        let mut princess = [Vec::new(), Vec::new()];
        for &e in w.holder.entities() {
            let Some(tower) = w.as_tower(e) else { continue };
            if tower.entity.data.king {
                continue;
            }
            let side = tower.entity.side();
            if side != 0 && side != 1 {
                env_error(format!("a princess tower of side {side}"));
            }
            princess[side as usize].push(e);
        }
        for (side, towers) in princess.iter().enumerate() {
            if towers.len() != 2 {
                env_error(format!("side {side} has {} princess towers, not two", towers.len()));
            }
        }
        for (seat, towers) in self.towers.iter_mut().enumerate() {
            for owner in 0..2 {
                let at = if owner == seat { 0 } else { 3 };
                let (a, b) = (princess[owner][0], princess[owner][1]);
                let x = |e| schema::to_seat_x(seat as i32, w.we(e).view.x);
                let a_left = x(a) <= x(b);
                towers[at] = kings[owner];
                towers[at + 1] = if a_left { a } else { b };
                towers[at + 2] = if a_left { b } else { a };
            }
        }
    }
}
