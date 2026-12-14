//! The RL environment (schema v4) on crsim: observation, mask, reward and info, byte-exact against
//! the reference env's recorded streams (`crsim-envref`).
//!
//! - `schema`: the layout and codes; `obs`/`mask`: how a decision is written into `out::Out`.
//! - `ladder::LadderEnv`: one battle and its episode; `env::Env` owns its buffers (search, tools).
//! - `vector::VecEnv`: N battles over contiguous arrays on a thread pool, with autoreset, fork_from
//!   and lookahead; `replay_run`: an episode started mid-replay (ReplayLabeller.Run).

pub mod buff_slots;
pub mod config;
pub mod elixir_count;
pub mod env;
pub mod facts;
pub mod fault;
pub mod ladder;
pub mod mask;
pub mod net_vocab;
pub mod obs;
pub mod out;
pub mod random;
pub mod replay_run;
pub mod schema;
pub mod seat_ids;
pub mod seat_view;
pub mod vector;
pub mod vocab;
