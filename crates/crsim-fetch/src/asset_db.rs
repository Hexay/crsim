//! The game's asset database as a content set serves it, and the data assets its chaos-config step
//! loads (client 16.x). The file is a container: `scdb`, little-endian u32 container version (1),
//! compression (1, zstd), compressed size and database size, the XXH3-128 of the database (low then
//! high u64, little-endian), then one zstd frame. The fingerprint's value for it is not its SHA-1, so
//! the container's own hash checks it. The database is SQLite: `meta` names each asset's path, type
//! and uuid; `asset` holds its `data`, `extref` and `format` (0 is JSON text).

use std::collections::HashMap;
use std::io::Read;

use crate::Error;
use crate::schema::AssetDatabase;
use crate::sqlite::{Cell, Database};

const HEADER: usize = 36;
const FORMAT_JSON: i64 = 0;
const FORMAT_BINARY: i64 = 1;
const REFERENCE_SEPARATOR: &str = " | ";

/// One data asset the chaos-config step loads, in the config's list order.
pub struct DataAsset {
    pub path: String,
    pub text: String,
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

fn le64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

/// The database a served container holds, checked against its hash.
pub fn unpack(served: &[u8]) -> Result<Vec<u8>, Error> {
    if served.len() < HEADER || &served[..4] != b"scdb" {
        return Err(Error(
            "not an asset database container (no scdb header)".into(),
        ));
    }
    let (version, compression) = (le32(served, 4), le32(served, 8));
    let (packed, size) = (le32(served, 12) as usize, le32(served, 16) as usize);
    if version != 1 || compression != 1 {
        return Err(Error(format!(
            "an asset database container of version {version} and compression {compression}; \
             the decoder reads version 1 with zstd (1)"
        )));
    }
    if packed > served.len() - HEADER {
        return Err(Error(format!(
            "the container declares {packed} compressed bytes; it holds fewer"
        )));
    }
    let mut frame = &served[HEADER..HEADER + packed];
    let mut database = Vec::with_capacity(size);
    ruzstd::decoding::StreamingDecoder::new(&mut frame)
        .map_err(|e| Error(format!("the container's zstd frame does not decode: {e}")))?
        .read_to_end(&mut database)
        .map_err(|e| Error(format!("the container's zstd frame does not decode: {e}")))?;
    if database.len() != size {
        return Err(Error(format!(
            "decoded {} bytes, the container declares {size}",
            database.len()
        )));
    }
    let hash = xxhash_rust::xxh3::xxh3_128(&database);
    if hash as u64 != le64(served, 20) || (hash >> 64) as u64 != le64(served, 28) {
        return Err(Error(
            "the database does not match the container's hash".into(),
        ));
    }
    Ok(database)
}

struct Asset {
    data: Cell,
    extref: Cell,
    format: i64,
}

/// The data assets the chaos-config step loads: each listed asset of the data asset type with JSON
/// data, in list order. A listed asset the database lacks, or of a format the client loads nothing
/// for, is left out as the client leaves it.
pub fn chaos_assets(database: &[u8], schema: &AssetDatabase) -> Result<Vec<DataAsset>, Error> {
    let db = Database::open(database)?;
    let meta = db.table("meta")?;
    let (m_path, m_type, m_uuid) = (
        meta.column("path")?,
        meta.column("assetType")?,
        meta.column("uuid")?,
    );
    let mut by_path: HashMap<String, Vec<(String, String)>> = HashMap::new();
    let mut by_uuid: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for row in &meta.rows {
        let path = row[m_path].text().unwrap_or_default();
        let kind = row[m_type].text().unwrap_or_default();
        by_path
            .entry(path.clone())
            .or_default()
            .push((path.clone(), kind.clone()));
        if let Some(uuid) = row[m_uuid].text() {
            by_uuid.entry(uuid).or_default().push((path, kind));
        }
    }
    let asset = db.table("asset")?;
    let (a_path, a_data, a_ext, a_format) = (
        asset.column("path")?,
        asset.column("data")?,
        asset.column("extref")?,
        asset.column("format")?,
    );
    let mut assets: HashMap<String, Asset> = HashMap::new();
    for row in asset.rows {
        let path = row[a_path].text().unwrap_or_default();
        let format = row[a_format].int();
        assets.insert(
            path,
            Asset {
                data: row[a_data].clone(),
                extref: row[a_ext].clone(),
                format,
            },
        );
    }
    let one = |map: &HashMap<String, Vec<(String, String)>>, column: &str, key: &str| match map
        .get(key)
    {
        None => Ok(None),
        Some(rows) if rows.len() == 1 => Ok(Some(rows[0].clone())),
        Some(_) => Err(Error(format!("more than one asset has the {column} {key}"))),
    };
    let config = &schema.chaos_config;
    match one(&by_path, "path", config)? {
        Some((_, kind)) if kind == schema.config_class => {}
        other => {
            let has = other
                .map(|(_, k)| format!(" (it has a {k})"))
                .unwrap_or_default();
            return Err(Error(format!(
                "the asset database has no {} at {config}{has}",
                schema.config_class
            )));
        }
    }
    let config_text = text(&assets, config, true)?.unwrap_or_default();
    let config_doc: serde_json::Value = serde_json::from_str(&config_text)
        .map_err(|e| Error(format!("{config} is not JSON: {e}")))?;
    let Some(list) = config_doc
        .get(&schema.config_list)
        .and_then(|l| l.as_array())
    else {
        return Err(Error(format!(
            "{config} has no list {}",
            schema.config_list
        )));
    };
    let mut out = Vec::new();
    for entry in list {
        let reference = entry.as_str().unwrap_or_default();
        let Some((path, uuid)) = reference.split_once(REFERENCE_SEPARATOR) else {
            return Err(Error(format!(
                "{config} lists {entry}, not \"<path> | <uuid>\""
            )));
        };
        let (p, u) = (one(&by_path, "path", path)?, one(&by_uuid, "uuid", uuid)?);
        let p = match (p, u) {
            (None, None) => continue,
            (Some(p), Some(u)) if p.0 == u.0 => p,
            _ => {
                return Err(Error(format!(
                    "{config} lists {reference}, whose path and uuid name different assets"
                )));
            }
        };
        if p.1 != schema.data_class {
            return Err(Error(format!(
                "{config} lists {path}, a {}; the decoder reads only a {}",
                p.1, schema.data_class
            )));
        }
        if let Some(text) = text(&assets, path, false)? {
            out.push(DataAsset {
                path: path.to_owned(),
                text,
            });
        }
    }
    Ok(out)
}

/// An asset's JSON text, or None when its format is one the client loads nothing for.
fn text(
    assets: &HashMap<String, Asset>,
    path: &str,
    required: bool,
) -> Result<Option<String>, Error> {
    let a = assets
        .get(path)
        .ok_or_else(|| Error(format!("the asset database has no data of {path}")))?;
    if let Some(ext) = a.extref.text() {
        return Err(Error(format!(
            "{path} lies outside the asset database ({ext}); the decoder reads none"
        )));
    }
    if a.format == FORMAT_BINARY {
        return Err(Error(format!(
            "{path} is in the binary asset form; the decoder reads JSON only"
        )));
    }
    if a.format != FORMAT_JSON {
        if required {
            return Err(Error(format!("{path} has the asset format {}", a.format)));
        }
        return Ok(None);
    }
    let bytes = match &a.data {
        Cell::Text(b) | Cell::Blob(b) => b,
        _ => return Err(Error(format!("{path} has no data"))),
    };
    let text = crate::game_files::text(bytes)?;
    if text.contains('\0') {
        return Err(Error(format!("{path} holds a NUL character")));
    }
    Ok(Some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_header_is_checked() {
        assert!(unpack(b"nope").is_err());
        let mut c = b"scdb".to_vec();
        for v in [2u32, 1, 0, 0] {
            c.extend(v.to_le_bytes());
        }
        c.extend([0u8; 16]);
        assert!(unpack(&c).unwrap_err().0.contains("version 2"));
    }
}
