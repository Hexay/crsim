//! Where the game's files are read from: a base laid out as the game's asset CDN serves them,
//! `<base>/<content sha>/fingerprint.json` and `<base>/<content sha>/<path>`. The base is the CDN,
//! another http(s) URL, or a local folder (a path or a `file:` URL) laid out the same way.

use std::path::PathBuf;
use std::time::Duration;

use crate::Error;

/// The game's public asset CDN.
pub const GAME_CDN: &str = "https://game-assets.clashroyaleapp.com/";

/// No identity is sent: a generic client name only.
const USER_AGENT: &str = "crsim-fetch";
const TIMEOUT: Duration = Duration::from_secs(120);
const BODY_LIMIT: u64 = 512 << 20;

pub enum AssetSource {
    Http { base: String, agent: ureq::Agent },
    Folder(PathBuf),
}

impl AssetSource {
    pub fn game_cdn() -> AssetSource {
        AssetSource::named(GAME_CDN).expect("the CDN URL is an http URL")
    }

    /// `cdn`, an http(s) URL, a `file:` URL or a folder path.
    pub fn named(setting: &str) -> Result<AssetSource, Error> {
        let s = setting.trim();
        if s == "cdn" {
            return Ok(AssetSource::game_cdn());
        }
        if s.starts_with("https://") || s.starts_with("http://") {
            let base = if s.ends_with('/') {
                s.to_owned()
            } else {
                format!("{s}/")
            };
            let config = ureq::Agent::config_builder()
                .timeout_global(Some(TIMEOUT))
                .user_agent(USER_AGENT)
                .build();
            return Ok(AssetSource::Http {
                base,
                agent: config.into(),
            });
        }
        if let Some(path) = s.strip_prefix("file://") {
            return Ok(AssetSource::Folder(PathBuf::from(path)));
        }
        if s.contains("://") {
            return Err(Error(format!(
                "an asset source is an http(s) URL or a folder: {s}"
            )));
        }
        Ok(AssetSource::Folder(PathBuf::from(s)))
    }

    pub fn fingerprint(&self, content_sha: &str) -> Result<Vec<u8>, Error> {
        self.read(&format!("{content_sha}/fingerprint.json"))
    }

    pub fn file(&self, content_sha: &str, path: &str) -> Result<Vec<u8>, Error> {
        self.read(&format!("{content_sha}/{path}"))
    }

    fn read(&self, relative: &str) -> Result<Vec<u8>, Error> {
        match self {
            AssetSource::Folder(root) => {
                let path = root.join(relative);
                std::fs::read(&path).map_err(|e| {
                    Error(format!("not in the asset source: {} ({e})", path.display()))
                })
            }
            AssetSource::Http { base, agent } => {
                let url = format!("{base}{relative}");
                let response = agent
                    .get(&url)
                    .call()
                    .map_err(|e| Error(format!("{url}: {e}")))?;
                response
                    .into_body()
                    .with_config()
                    .limit(BODY_LIMIT)
                    .read_to_vec()
                    .map_err(|e| Error(format!("{url}: {e}")))
            }
        }
    }
}

impl std::fmt::Display for AssetSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AssetSource::Http { base, .. } => f.write_str(base),
            AssetSource::Folder(p) => write!(f, "{}", p.display()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(
            matches!(AssetSource::named("cdn").unwrap(), AssetSource::Http { base, .. } if base == GAME_CDN)
        );
        assert!(
            matches!(AssetSource::named("http://x/y").unwrap(), AssetSource::Http { base, .. } if base == "http://x/y/")
        );
        assert!(
            matches!(AssetSource::named("file:///a/b").unwrap(), AssetSource::Folder(p) if p == std::path::Path::new("/a/b"))
        );
        assert!(AssetSource::named("ftp://x").is_err());
    }
}
