//! Builds the game tables of a data version into a folder: one JSON file per table plus
//! `actions.json`, each tile map of the set under its own path (`tilemaps/<name>.csv`), and
//! `build.properties`, which records what the folder was built from. A folder whose stamp already
//! matches is left as it is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::cache::{AssetCache, Fingerprint};
use crate::export::Export;
use crate::game_files::{self, GameFiles};
use crate::model::LoadModel;
use crate::resolve::Resolver;
use crate::schema::Schema;
use crate::source::AssetSource;
use crate::versions::{self, DataVersion};
use crate::{Error, pyjson};

/// The version of the decoder's output; raise it when the tables it writes change.
pub const DECODER: u32 = 3;
pub const STAMP: &str = "build.properties";

/// Builds a data version's tables into `folder`, unless the folder's stamp already matches (and
/// not `force`). Returns whether it built.
pub fn build(
    version: &DataVersion,
    source: &AssetSource,
    cache: &AssetCache,
    folder: &Path,
    force: bool,
) -> Result<bool, Error> {
    let schema = Schema::load(&version.client_version)?;
    let read = match &version.logic_of {
        Some(base) => logic_base(version, &versions::of(base)?, source, cache, &schema)?,
        None => version.clone(),
    };
    let wanted = stamp(version, &read, &schema);
    if !force && std::fs::read_to_string(folder.join(STAMP)).is_ok_and(|s| s == wanted) {
        return Ok(false);
    }
    let mut files = GameFiles::fetch(&read, source, cache, schema.asset_database.as_ref())?;
    files.data_version.clone_from(&version.version);
    files.content_sha.clone_from(&version.content_sha);
    let documents = decode(&files, &schema)?;
    replace_folder(folder, |staging| {
        for (name, text) in &documents {
            std::fs::write(staging.join(format!("{name}.json")), text)?;
        }
        for (path, text) in files.tile_maps() {
            let file = staging.join(path);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(file, text)?;
        }
        std::fs::write(staging.join(STAMP), &wanted)?;
        Ok(())
    })?;
    Ok(true)
}

/// The documents of a set's tables, file name without extension to the text written.
pub fn decode(files: &GameFiles, schema: &Schema) -> Result<Vec<(String, String)>, Error> {
    let model = LoadModel::build(schema, files)?;
    let resolver = Resolver::new(model, schema).resolve();
    let export = Export::new(schema, files, &resolver);
    Ok(export
        .documents()?
        .into_iter()
        .map(|(name, doc)| (name, pyjson::indented(&doc, 1) + "\n"))
        .collect())
}

/// What a folder is built from, as `key=value` lines sorted by key: the data version's files, the
/// decoder, the client schema's digest, and for a logic alias the version it was read as.
fn stamp(version: &DataVersion, read: &DataVersion, schema: &Schema) -> String {
    let mut p = BTreeMap::new();
    if read.version != version.version {
        p.insert("logic_of", format!("{}/{}", read.version, read.content_sha));
    }
    p.insert("data_version", version.version.clone());
    p.insert("content_sha", version.content_sha.clone());
    p.insert("client_version", version.client_version.clone());
    p.insert("decoder", DECODER.to_string());
    p.insert("schema", schema.digest.clone());
    p.into_iter().map(|(k, v)| format!("{k}={v}\n")).collect()
}

/// The version a logic alias is built from, once every file the export reads is shown identical
/// in both sets' fingerprints.
fn logic_base(
    alias: &DataVersion,
    base: &DataVersion,
    source: &AssetSource,
    cache: &AssetCache,
    schema: &Schema,
) -> Result<DataVersion, Error> {
    if base.logic_of.is_some() || base.client_version != alias.client_version {
        return Err(Error(format!(
            "{} is declared to read as {}: an alias itself, or of another client version",
            alias.version, base.version
        )));
    }
    let a = cache.fingerprint(source, &alias.content_sha)?;
    let b = cache.fingerprint(source, &base.content_sha)?;
    let differ = differing(&a, &b, schema);
    if !differ.is_empty() {
        return Err(Error(format!(
            "refused alias: {} ({}) is declared to read as {} ({}), but files the export reads differ: {differ:?}",
            alias.version, alias.content_sha, base.version, base.content_sha
        )));
    }
    Ok(base.clone())
}

/// The paths the export reads whose SHA-1 differs between the sets, or that one set lacks.
fn differing(a: &Fingerprint, b: &Fingerprint, schema: &Schema) -> Vec<String> {
    let read = |f: &Fingerprint| -> BTreeMap<String, String> {
        let db = schema.asset_database.as_ref().map(|d| d.file.as_str());
        f.files
            .iter()
            .filter(|e| game_files::read(&e.path) || Some(e.path.as_str()) == db)
            .map(|e| (e.path.clone(), e.sha1.clone()))
            .collect()
    };
    let (x, y) = (read(a), read(b));
    let paths: BTreeSet<&String> = x.keys().chain(y.keys()).collect();
    paths
        .into_iter()
        .filter(|p| x.get(*p) != y.get(*p))
        .cloned()
        .collect()
}

/// Fills a fresh staging folder beside `folder`, then moves it into place. An existing folder is
/// replaced only if it is empty or holds a stamp, so a wrong `--out` cannot delete other files.
fn replace_folder(
    folder: &Path,
    fill: impl FnOnce(&Path) -> Result<(), Error>,
) -> Result<(), Error> {
    if folder.exists()
        && !folder.join(STAMP).is_file()
        && std::fs::read_dir(folder)?.next().is_some()
    {
        return Err(Error(format!(
            "{} is not empty and holds no {STAMP}; refusing to replace it",
            folder.display()
        )));
    }
    let parent = folder
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let staging: PathBuf = parent.join(format!(".{name}.{}.staging", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let result = fill(&staging).and_then(|_| {
        if folder.exists() {
            std::fs::remove_dir_all(folder)?;
        }
        std::fs::rename(&staging, folder)?;
        Ok(())
    });
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}
