//! Reaches the game's asset CDN: `cargo test -p crsim-fetch -- --ignored`. Two requests only.

use crsim_fetch::cache::AssetCache;
use crsim_fetch::game_files::{self, MANIFEST};
use crsim_fetch::source::AssetSource;
use crsim_fetch::versions;

#[test]
#[ignore = "fetches from the game's asset CDN"]
fn cdn_serves_a_known_version() {
    let version = versions::known().pop().expect("a known version");
    let dir = std::env::temp_dir().join(format!("crsim-fetch-network-{}", std::process::id()));
    let cache = AssetCache::new(&dir);
    let source = AssetSource::game_cdn();
    let fingerprint = cache
        .fingerprint(&source, &version.content_sha)
        .expect("fingerprint");
    assert_eq!(fingerprint.sha, version.content_sha);
    let entry = fingerprint
        .entry(MANIFEST)
        .expect("the set lists the manifest");
    let served = cache
        .file(&source, &version.content_sha, entry)
        .expect("manifest");
    let text = game_files::text(&game_files::decode(&served).expect("LZMA")).expect("UTF-8");
    assert!(text.contains("Path"));
    let _ = std::fs::remove_dir_all(&dir);
}
