//! One game table: its name and id, its data version, and its rows by name in creation order.

use indexmap::IndexMap;

use super::game_row::GameRow;
use super::game_tables::StateError;

pub struct GameTable {
    name: String,
    id: String,
    version: String,
    content_sha: String,
    rows: IndexMap<String, GameRow>,
}

impl GameTable {
    pub(crate) fn new(
        name: String,
        id: String,
        version: String,
        content_sha: String,
        rows: IndexMap<String, GameRow>,
    ) -> Self {
        GameTable {
            name,
            id,
            version,
            content_sha,
            rows,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn content_sha(&self) -> &str {
        &self.content_sha
    }

    /// Every row, in creation order.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = &GameRow> {
        self.rows.values()
    }

    pub fn has(&self, row_name: &str) -> bool {
        self.rows.contains_key(row_name)
    }

    pub fn row(&self, row_name: &str) -> Result<&GameRow, StateError> {
        self.rows
            .get(row_name)
            .ok_or_else(|| StateError(format!("the {} table has no row {}", self.name, row_name)))
    }
}
