//! Client 17.456: the pull actions the BarbarianKing's ability runs on its pull area.
//! A claim lists the resolved objects closest-first on the context, a run on the context starts an
//! action on each listed object, and an arc pull moves its object to its ring slot round a point.

pub mod arc_pull;
pub mod arc_pull_run;
pub mod claim_locks;
pub mod landing;
pub mod run_on_context;
