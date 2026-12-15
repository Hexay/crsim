//! The game-table loader: JNode (lenient JSON reads), the number helpers, and
//! GameTables/Table/Row with the action graph.

pub mod alloc_count;
pub mod alloc_sites;
pub mod battle;
pub mod jnode;
pub mod num_parse;
pub mod refusal;

pub use jnode::JNode;
pub use refusal::Refusal;
