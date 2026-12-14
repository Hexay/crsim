//! Net-guided Gumbel root search over crsim battles, the expert of expert iteration.
//! The net is a batched callback (`Evaluator`); without one the
//! search runs on the hand evaluation and the scripted rollout policy.

pub mod actions;
pub mod env;
pub mod env_search;
pub mod evaluator;
pub mod game_env;
pub mod game_obs;
pub mod gumbel;
pub mod search;
mod sim;

pub use env::SearchEnv;
pub use env_search::EnvSearch;
pub use evaluator::{Batch, Evaluator, NoNet, Output};
pub use game_env::GameEnv;
pub use search::{Rollout, SearchConfig, SearchResult, search};
