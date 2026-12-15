//! The local cache of the game's files, so each is fetched once: `assets/<sha1>` (a file as served,
//! named by the SHA-1 its fingerprint lists, so one shared by several sets is kept once) and
//! `fingerprints/<content sha>.json`. A file is checked before it is kept and when read back; one
//! that fails is fetched again.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha1::{Digest, Sha1};

use crate::Error;
use crate::schema::hex;
use crate::source::AssetSource;

/// The files of a content set, as its `fingerprint.json` lists them.
#[derive(Clone, Debug, Deserialize)]
pub struct Fingerprint {
    pub sha: String,
    /// The CDN's label of the set (not the data version).
    #[serde(rename = "version", default)]
    pub label: String,
    pub files: Vec<Entry>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Entry {
    #[serde(rename = "file")]
    pub path: String,
    #[serde(rename = "sha")]
    pub sha1: String,
}

impl Fingerprint {
    pub fn parse(json: &[u8]) -> Result<Fingerprint, Error> {
        serde_json::from_slice(json)
            .map_err(|e| Error(format!("a fingerprint that does not read: {e}")))
    }

    pub fn entry(&self, path: &str) -> Option<&Entry> {
        self.files.iter().rev().find(|e| e.path == path)
    }
}

pub type FetchHook = Box<dyn Fn(&str)>;

pub struct AssetCache {
    root: PathBuf,
    /// Called with each path fetched from the source.
    pub on_fetch: Option<FetchHook>,
}

impl AssetCache {
    pub fn new(root: impl Into<PathBuf>) -> AssetCache {
        AssetCache {
            root: root.into(),
            on_fetch: None,
        }
    }

    pub fn fingerprint(
        &self,
        source: &AssetSource,
        content_sha: &str,
    ) -> Result<Fingerprint, Error> {
        let path = self
            .root
            .join("fingerprints")
            .join(format!("{content_sha}.json"));
        if let Ok(bytes) = std::fs::read(&path)
            && let Ok(cached) = Fingerprint::parse(&bytes)
            && cached.sha == content_sha
        {
            return Ok(cached);
        }
        self.fetched(&format!("{content_sha}/fingerprint.json"));
        let served = source.fingerprint(content_sha)?;
        let fingerprint = Fingerprint::parse(&served)?;
        if fingerprint.sha != content_sha {
            return Err(Error(format!(
                "the fingerprint {source} serves for {content_sha} is of {}",
                fingerprint.sha
            )));
        }
        write_atomic(&path, &served)?;
        Ok(fingerprint)
    }

    /// A file of a set, checked against the SHA-1 its fingerprint lists.
    pub fn file(
        &self,
        source: &AssetSource,
        content_sha: &str,
        entry: &Entry,
    ) -> Result<Vec<u8>, Error> {
        let want = entry.sha1.clone();
        self.file_checked(source, content_sha, entry, &move |served: &[u8]| {
            let got = sha1_hex(served);
            if got == want {
                Ok(())
            } else {
                Err(Error(format!(
                    "it has SHA-1 {got}; the fingerprint lists {want}"
                )))
            }
        })
    }

    /// A file of a set checked by a check of its own; kept under its listed SHA-1 all the same.
    pub fn file_checked(
        &self,
        source: &AssetSource,
        content_sha: &str,
        entry: &Entry,
        check: &dyn Fn(&[u8]) -> Result<(), Error>,
    ) -> Result<Vec<u8>, Error> {
        let path = self.root.join("assets").join(&entry.sha1);
        if let Ok(cached) = std::fs::read(&path)
            && check(&cached).is_ok()
        {
            return Ok(cached);
        }
        self.fetched(&format!("{content_sha}/{}", entry.path));
        let served = source.file(content_sha, &entry.path)?;
        check(&served).map_err(|e| Error(format!("{} from {source}: {e}", entry.path)))?;
        write_atomic(&path, &served)?;
        Ok(served)
    }

    fn fetched(&self, what: &str) {
        if let Some(f) = &self.on_fetch {
            f(what);
        }
    }
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    hex(&Sha1::digest(bytes))
}

/// Writes a file whole or not at all: a temporary file beside it, then renamed into place.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let parent = path
        .parent()
        .ok_or_else(|| Error(format!("no folder for {}", path.display())))?;
    std::fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetches_once_and_refetches_a_bad_copy() {
        let dir = crate::testdir::TestDir::new("cache");
        let src = dir.path().join("src/abc");
        std::fs::create_dir_all(&src).unwrap();
        let fp = r#"{"sha":"abc","version":"x","files":[{"file":"a.txt","sha":"SHA"}]}"#;
        let sha = sha1_hex(b"hello");
        std::fs::write(src.join("fingerprint.json"), fp.replace("SHA", &sha)).unwrap();
        std::fs::write(src.join("a.txt"), b"hello").unwrap();
        let source = AssetSource::Folder(dir.path().join("src"));
        let cache = AssetCache::new(dir.path().join("cache"));
        let f = cache.fingerprint(&source, "abc").unwrap();
        assert_eq!(f.label, "x");
        assert_eq!(cache.file(&source, "abc", &f.files[0]).unwrap(), b"hello");
        std::fs::write(dir.path().join("cache/assets").join(&sha), b"bad").unwrap();
        assert_eq!(cache.file(&source, "abc", &f.files[0]).unwrap(), b"hello");
        std::fs::write(src.join("a.txt"), b"other").unwrap();
        std::fs::remove_file(dir.path().join("cache/assets").join(&sha)).unwrap();
        assert!(cache.file(&source, "abc", &f.files[0]).is_err());
        assert!(cache.fingerprint(&source, "abd").is_err());
    }
}
