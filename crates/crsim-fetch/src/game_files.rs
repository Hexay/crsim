//! The data files of one content set, decoded to text: everything under `csv_logic/`,
//! `csv_client/` and `tilemaps/`, `data_manifest.toml`, and the chaos-config step's data assets
//! when the schema names the asset database. A file as served is 5 bytes of LZMA properties, the
//! 4-byte little-endian decoded size, then an LZMA1 stream; its text is UTF-8, line breaks as `\n`.

use std::collections::BTreeMap;

use crate::asset_db::{self, DataAsset};
use crate::cache::{AssetCache, Fingerprint};
use crate::schema::AssetDatabase;
use crate::source::AssetSource;
use crate::versions::DataVersion;
use crate::{Error, csv};

pub const TILE_MAPS: &str = "tilemaps/";
const FOLDERS: [&str; 3] = ["csv_logic/", "csv_client/", TILE_MAPS];
pub const MANIFEST: &str = "data_manifest.toml";
const HEADER: usize = 9;

pub struct GameFiles {
    pub data_version: String,
    pub content_sha: String,
    pub texts: BTreeMap<String, String>,
    pub chaos_assets: Vec<DataAsset>,
}

/// Whether the table build reads a file of this path.
pub fn read(path: &str) -> bool {
    FOLDERS.iter().any(|f| path.starts_with(f)) || path == MANIFEST
}

impl GameFiles {
    /// Fetches (through the cache) and decodes the files of a data version.
    pub fn fetch(
        version: &DataVersion,
        source: &AssetSource,
        cache: &AssetCache,
        database: Option<&AssetDatabase>,
    ) -> Result<GameFiles, Error> {
        let fingerprint = cache.fingerprint(source, &version.content_sha)?;
        let mut texts = BTreeMap::new();
        for entry in fingerprint.files.iter().filter(|e| read(&e.path)) {
            let raw = cache.file(source, &version.content_sha, entry)?;
            let decoded = decode(&raw).and_then(|b| text(&b));
            texts.insert(
                entry.path.clone(),
                decoded.map_err(|e| Error(format!("{}: {e}", entry.path)))?,
            );
        }
        if !texts.contains_key(MANIFEST) {
            return Err(Error(format!(
                "the fingerprint of {} lists no {MANIFEST}",
                version.content_sha
            )));
        }
        let chaos_assets = match database {
            Some(db) => chaos(&fingerprint, version, source, cache, db)?,
            None => Vec::new(),
        };
        Ok(GameFiles {
            data_version: version.version.clone(),
            content_sha: version.content_sha.clone(),
            texts,
            chaos_assets,
        })
    }

    pub fn text(&self, path: &str) -> Option<&str> {
        self.texts.get(path).map(String::as_str)
    }

    /// Every tile map's text, by path, sorted by path.
    pub fn tile_maps(&self) -> impl Iterator<Item = (&String, &String)> {
        self.texts.iter().filter(|(p, _)| p.starts_with(TILE_MAPS))
    }
}

fn chaos(
    fingerprint: &Fingerprint,
    version: &DataVersion,
    source: &AssetSource,
    cache: &AssetCache,
    db: &AssetDatabase,
) -> Result<Vec<DataAsset>, Error> {
    let entry = fingerprint.entry(&db.file).ok_or_else(|| {
        Error(format!(
            "the fingerprint of {} lists no {}",
            version.content_sha, db.file
        ))
    })?;
    let check = |served: &[u8]| asset_db::unpack(served).map(|_| ());
    let served = cache.file_checked(source, &version.content_sha, entry, &check)?;
    asset_db::unpack(&served)
        .and_then(|database| asset_db::chaos_assets(&database, db))
        .map_err(|e| Error(format!("{}: {e}", entry.path)))
}

/// One file as served, decoded to its bytes.
pub fn decode(raw: &[u8]) -> Result<Vec<u8>, Error> {
    if raw.len() < HEADER {
        return Err(Error("shorter than the 9-byte header".into()));
    }
    if raw[0] >= 9 * 5 * 5 {
        return Err(Error("invalid LZMA properties".into()));
    }
    let size = u32::from_le_bytes(raw[5..9].try_into().expect("4 bytes")) as u64;
    let out = inflate(raw, Some(size)).or_else(|_| inflate(raw, None))?;
    if out.len() as u64 != size {
        return Err(Error(format!(
            "decoded {} bytes, the header declares {size}",
            out.len()
        )));
    }
    Ok(out)
}

/// An LZMA stream of the 5 property bytes and the data after the size; None: an end marker.
fn inflate(raw: &[u8], size: Option<u64>) -> Result<Vec<u8>, Error> {
    let mut stream = Vec::with_capacity(raw.len() - 4);
    stream.extend_from_slice(&raw[..5]);
    stream.extend_from_slice(&raw[HEADER..]);
    let options = lzma_rs::decompress::Options {
        unpacked_size: lzma_rs::decompress::UnpackedSize::UseProvided(size),
        ..Default::default()
    };
    let mut out = Vec::new();
    lzma_rs::lzma_decompress_with_options(&mut stream.as_slice(), &mut out, &options)
        .map_err(|e| Error(format!("LZMA: {e}")))?;
    Ok(out)
}

/// Decoded bytes as text: strict UTF-8, line breaks as `\n`.
pub fn text(bytes: &[u8]) -> Result<String, Error> {
    let s = std::str::from_utf8(bytes).map_err(|_| Error("not UTF-8".into()))?;
    Ok(csv::universal_newlines(s))
}

/// A file as the CDN serves it: the game's LZMA framing around `text`.
#[cfg(test)]
pub fn encode(text: &[u8]) -> Vec<u8> {
    let options = lzma_rs::compress::Options {
        unpacked_size: lzma_rs::compress::UnpackedSize::SkipWritingToHeader,
    };
    let mut packed = Vec::new();
    lzma_rs::lzma_compress_with_options(&mut &text[..], &mut packed, &options).expect("in memory");
    let mut out = packed[..5].to_vec();
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(&packed[5..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_game_framing() {
        let text = "Name,Hp\nString,int\r\nKnight,100\r\n".repeat(20);
        let decoded = decode(&encode(text.as_bytes())).unwrap();
        assert_eq!(decoded, text.as_bytes());
        assert_eq!(super::text(&decoded).unwrap(), text.replace("\r\n", "\n"));
    }

    #[test]
    fn refuses_bad_framing() {
        assert!(decode(&[0; 4]).is_err());
        assert!(decode(&[255, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
        let mut wrong_size = encode(b"abc");
        wrong_size[5] = 9;
        assert!(decode(&wrong_size).is_err());
        assert!(super::text(&[0xff]).is_err());
    }

    #[test]
    fn read_filter() {
        assert!(read("csv_logic/a.csv") && read("tilemaps/x.csv") && read(MANIFEST));
        assert!(!read("sc/ui.sc") && !read("assets.scdb"));
    }
}
