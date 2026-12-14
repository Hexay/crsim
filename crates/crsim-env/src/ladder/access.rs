//! What a LadderEnv tells of its episode: the battle, the seeds and decks, the seats' counts.

use std::sync::Arc;

use crsim_core::battle::r#match::ladder_match::LadderMatch;
use crsim_core::battle::unit::player_commands::PlayerCommands;
use crsim_core::battle::unit::standard1v1_battle::Standard1v1Battle;

use super::{LadderEnv, Shared};
use crate::config::{EnvConfig, SideSetup};
use crate::fault::EnvFault;
use crate::vocab::Vocabulary;

impl LadderEnv {
    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    pub fn config(&self) -> &EnvConfig {
        &self.shared.config
    }

    pub fn vocabulary(&self) -> &Vocabulary {
        &self.shared.vocabulary
    }

    /// The battle, for a tool that reads more than the observation.
    pub fn battle(&self) -> &Standard1v1Battle {
        self.standard.as_ref().expect("a reset env")
    }

    pub fn battle_mut(&mut self) -> &mut Standard1v1Battle {
        self.standard.as_mut().expect("a reset env")
    }

    pub fn commands(&self) -> &PlayerCommands {
        &self.commands
    }

    pub(crate) fn ladder(&self) -> &LadderMatch {
        self.battle().ladder().expect("a ladder match")
    }

    pub fn started(&self) -> bool {
        self.standard.is_some()
    }

    pub fn done(&self) -> bool {
        self.done
    }

    pub fn truncated(&self) -> bool {
        self.truncated
    }

    pub fn fault(&self) -> Option<&EnvFault> {
        self.fault.as_ref()
    }

    pub fn tick(&self) -> i32 {
        self.battle().battle.tick()
    }

    pub fn over(&mut self) -> bool {
        self.battle_mut().is_over()
    }

    pub fn seed(&self) -> i32 {
        self.seed
    }

    pub fn decks(&self) -> &[Vec<String>; 2] {
        &self.decks
    }

    pub fn slots(&self) -> &[Vec<i32>; 2] {
        &self.slots
    }

    pub fn setups(&self) -> &[Option<SideSetup>; 2] {
        &self.setups
    }

    pub fn replay_setup(&self) -> bool {
        self.replay_setup
    }

    pub fn episode_step(&self) -> i32 {
        self.episode_step
    }

    pub fn action_log(&self) -> &[i32] {
        &self.action_log
    }

    pub fn enemy_seen(&self, seat: i32) -> &[String] {
        &self.enemy_seen[seat as usize]
    }

    pub fn elixir_counted(&self, side: i32) -> i32 {
        self.elixir_counts[side as usize].count.elixir()
    }

    pub fn last_refusal(&self, side: i32) -> i32 {
        self.last_refusal[side as usize]
    }

    pub fn battle_id(&self, seat: i32, id: i32) -> i32 {
        self.seat_ids.battle_id(seat, id)
    }

    /// The arenas a written replay names: the replay's, else EnvConfig.arena twice.
    pub fn arenas(&self) -> Result<Vec<Option<String>>, String> {
        if let Some(arenas) = &self.replay_arenas {
            return Ok(arenas.clone());
        }
        match &self.shared.config.arena {
            Some(arena) => Ok(vec![Some(arena.clone()), Some(arena.clone())]),
            None => Err(format!(
                "no arena named for a fresh episode: EnvConfig.arena names the row of the {} table both \
                 players' avatars name in a written replay",
                crsim_core::battle::replay::scenario_writer::ARENAS
            )),
        }
    }

    pub(crate) fn level(&self, side: i32, deck_index: i32) -> i32 {
        match &self.deck_levels {
            None => self.shared.config.level,
            Some(levels) => levels[side as usize][deck_index as usize],
        }
    }

    /// Each side's card levels by deck index.
    pub fn deck_levels(&self) -> [Vec<i32>; 2] {
        [0, 1].map(|side| (0..self.decks[side].len() as i32).map(|i| self.level(side as i32, i)).collect())
    }
}
