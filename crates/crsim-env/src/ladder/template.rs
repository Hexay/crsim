//! The battle a fresh reset starts from: `Standard1v1Battle::new` for one pair of towers, before the seed.
//! It reads no seed, deck or level, so a clone of it is the battle a new build would give, its record
//! caches already warm; the clone is seeded and dealt exactly as a new build is (see `reset.rs`).

use std::sync::Arc;

use crsim_core::battle::unit::standard1v1_battle::{Standard1v1Battle, Towers};
use crsim_tables::battle::data::game_tables::GameTables;

use crate::fault::built;

pub(crate) struct Template {
    towers: [Towers; 2],
    battle: Standard1v1Battle,
}

impl super::LadderEnv {
    /// The next reset builds its battle anew, as a new env's first does (tests/reset_template.rs).
    pub fn forget_template(&mut self) {
        self.template = None;
    }
}

/// The towers' battle, cloned from `kept` when it was built for the same towers, else built and kept.
pub(crate) fn battle_for(kept: &mut Option<Arc<Template>>, tables: &Arc<GameTables>, towers: &[Towers; 2]) -> Standard1v1Battle {
    if let Some(template) = kept.as_ref().filter(|t| t.towers == *towers) {
        return template.battle.clone();
    }
    let battle = built(Standard1v1Battle::new(tables, towers, true));
    *kept = Some(Arc::new(Template { towers: towers.clone(), battle: battle.clone() }));
    battle
}
