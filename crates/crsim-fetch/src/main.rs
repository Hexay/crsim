use std::cell::Cell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use crsim_fetch::build::{self, STAMP};
use crsim_fetch::cache::AssetCache;
use crsim_fetch::source::AssetSource;
use crsim_fetch::{Error, versions};

const USAGE: &str = "usage:
  crsim-fetch versions
  crsim-fetch tables <data-version>... [--out DIR] [--cache DIR] [--source cdn|URL|DIR] [--force] [-v]

tables builds each version's game tables into --out (one version only), else $CRSIM_TABLES (one
version only), else ~/.crsim/tables/<data-version>. Downloads are cached in --cache, else
$CRSIM_CACHE, else ~/.crsim/cache. The default source is the game's public asset CDN.";

struct Args {
    versions: Vec<String>,
    out: Option<PathBuf>,
    cache: Option<PathBuf>,
    source: String,
    force: bool,
    verbose: bool,
}

fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, Error> {
    let mut a = Args {
        versions: Vec::new(),
        out: None,
        cache: None,
        source: "cdn".into(),
        force: false,
        verbose: false,
    };
    while let Some(arg) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .ok_or_else(|| Error(format!("{name} needs a value")))
        };
        match arg.as_str() {
            "--out" => a.out = Some(value("--out")?.into()),
            "--cache" => a.cache = Some(value("--cache")?.into()),
            "--source" => a.source = value("--source")?,
            "--force" => a.force = true,
            "-v" | "--verbose" => a.verbose = true,
            s if s.starts_with('-') => return Err(Error(format!("unknown option {s}"))),
            _ => a.versions.push(arg),
        }
    }
    Ok(a)
}

fn home() -> Result<PathBuf, Error> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| Error("HOME is not set".into()))
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The folder a version is built into; `$CRSIM_TABLES` only when it holds no other version.
fn out_dir(a: &Args, version: &str) -> Result<PathBuf, Error> {
    if a.versions.len() > 1 && a.out.is_some() {
        return Err(Error(
            "--out names the folder of one version; build one version at a time".into(),
        ));
    }
    if let Some(out) = &a.out {
        return Ok(out.clone());
    }
    if a.versions.len() == 1
        && let Some(dir) = env_path("CRSIM_TABLES")
    {
        let stamp = std::fs::read_to_string(dir.join(STAMP)).unwrap_or_default();
        let other = stamp
            .lines()
            .find_map(|l| l.strip_prefix("data_version="))
            .filter(|v| *v != version);
        if let Some(other) = other {
            return Err(Error(format!(
                "CRSIM_TABLES ({}) holds the tables of {other}; pass --out to build {version}",
                dir.display()
            )));
        }
        return Ok(dir);
    }
    Ok(home()?.join(".crsim/tables").join(version))
}

fn tables(a: Args) -> Result<(), Error> {
    if a.versions.is_empty() {
        return Err(Error(USAGE.into()));
    }
    let cache_root = match a.cache.clone().or_else(|| env_path("CRSIM_CACHE")) {
        Some(c) => c,
        None => home()?.join(".crsim/cache"),
    };
    let source = AssetSource::named(&a.source)?;
    let fetched = Rc::new(Cell::new(0usize));
    let mut cache = AssetCache::new(&cache_root);
    let (counter, verbose) = (fetched.clone(), a.verbose);
    cache.on_fetch = Some(Box::new(move |path: &str| {
        counter.set(counter.get() + 1);
        if verbose {
            eprintln!("fetch {path}");
        }
    }));
    for name in &a.versions {
        let version = versions::of(name)?;
        let folder = out_dir(&a, name)?;
        eprintln!(
            "{name}: building from {source} (cache {})",
            cache_root.display()
        );
        let before = fetched.get();
        let built = build::build(&version, &source, &cache, &folder, a.force)?;
        let state = if built { "built" } else { "up to date" };
        eprintln!("{name}: {state}, {} files fetched", fetched.get() - before);
        println!("{}", folder.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        Some("versions") => {
            for v in versions::known() {
                let alias = v
                    .logic_of
                    .map(|b| format!(" (logic of {b})"))
                    .unwrap_or_default();
                println!(
                    "{}\tclient {}\tcontent {}{alias}",
                    v.version, v.client_version, v.content_sha
                );
            }
            Ok(())
        }
        Some("tables") => parse(args).and_then(tables),
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(Error(USAGE.into())),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("crsim-fetch: {e}");
            ExitCode::FAILURE
        }
    }
}
