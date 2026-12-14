//! A row named again while it is still being built: a reference back into a cycle of rows. It
//! answers as the row it names once that row is built (`ActionTree::resolve`), one lookup
//! in place of delegating accessors.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "$class", rename = "CycleReference")]
pub struct CycleReference {
    pub name: String,
}

impl CycleReference {
    pub fn new(name: impl Into<String>) -> Self {
        CycleReference { name: name.into() }
    }
}
