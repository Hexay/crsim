//! The data versions the decoder can build: each one's client schema and the content sha its files
//! are served under (`data/versions.json`). The CDN labels a set with a version of its own, so the
//! data version is named here, never taken from the CDN.

use indexmap::IndexMap;
use serde::Deserialize;

use crate::Error;

const VERSIONS: &str = include_str!("../data/versions.json");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataVersion {
    pub version: String,
    pub client_version: String,
    pub content_sha: String,
    /// The version whose files this one's tables are built from, when every file the export reads
    /// is the same in both sets (a logic alias).
    pub logic_of: Option<String>,
}

#[derive(Deserialize)]
struct Entry {
    client_version: String,
    content_sha: String,
    #[serde(default)]
    logic_of: Option<String>,
}

/// Every known data version, in the order listed.
pub fn known() -> Vec<DataVersion> {
    let map: IndexMap<String, Entry> =
        serde_json::from_str(VERSIONS).expect("data/versions.json is valid");
    map.into_iter()
        .map(|(version, e)| DataVersion {
            version,
            client_version: e.client_version,
            content_sha: e.content_sha,
            logic_of: e.logic_of.filter(|l| !l.is_empty()),
        })
        .collect()
}

/// The data version of that name.
pub fn of(version: &str) -> Result<DataVersion, Error> {
    let all = known();
    let names: Vec<&str> = all.iter().map(|v| v.version.as_str()).collect();
    let listed = names.join(", ");
    all.iter()
        .find(|v| v.version == version)
        .cloned()
        .ok_or_else(|| {
            Error(format!(
                "data version {version} is not one the decoder knows; known: {listed}"
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_version_names_a_bundled_schema() {
        for v in known() {
            crate::schema::Schema::load(&v.client_version).unwrap();
            assert_eq!(v.content_sha.len(), 40);
            if let Some(base) = &v.logic_of {
                assert!(of(base).unwrap().logic_of.is_none());
            }
        }
        assert!(of("0.0.0").is_err());
    }
}
