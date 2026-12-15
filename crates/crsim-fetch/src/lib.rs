//! Builds crsim's game tables (the JSON folder `crsim-tables` loads) from the game's own data
//! files, fetched from the game's public asset CDN: fetch and check (`source`, `cache`), decode
//! (`game_files`, `asset_db`), read as the client does (`model`, `resolve`) and write (`export`).

pub mod asset_db;
pub mod build;
pub mod cache;
pub mod csv;
pub mod export;
pub mod game_files;
pub mod model;
pub mod pyjson;
pub mod resolve;
pub mod schema;
pub mod source;
pub mod sqlite;
pub mod toml_doc;
pub mod value;
pub mod versions;

#[cfg(test)]
mod pipeline_tests;
#[cfg(test)]
mod testdir;

use std::fmt;

#[derive(Debug)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        Error(e.to_string())
    }
}
