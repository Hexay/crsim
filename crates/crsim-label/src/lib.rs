//! Replay labelling for behavioural cloning on crsim. `outcome`: each replay's result for
//! the index and the value target; `labeller`: the label rows on crsim_env's replay run; `pins`: the ref-label
//! gate against the reference labeller's labels; `container`: the rows on disk; `scrub`: the marker of copies both refuse.

pub mod container;
pub mod digest;
pub mod files;
pub mod labeller;
pub mod labels;
pub mod outcome;
pub mod pins;
pub mod scrub;
pub mod tile;
