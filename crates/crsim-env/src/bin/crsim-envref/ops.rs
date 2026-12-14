//! One scenario file replayed op by op on a VecEnv; see crsim/envref for the format.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use crsim_env::config::{EnvConfig, SideSetup};
use crsim_env::ladder::Shared;
use crsim_env::schema::{ACTIONS, INFO_INTS, SEAT_INTS};
use crsim_env::vector::{ForkDeal, VecEnv};
use crsim_tables::battle::data::game_tables::GameTables;

pub struct Report {
    pub ops: usize,
    pub first_diff: Option<String>,
}

fn fnv(bytes: impl Iterator<Item = u8>) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn fnv_ints(ints: &[i32]) -> String {
    fnv(ints.iter().flat_map(|i| i.to_le_bytes()))
}

fn ints(v: &Value) -> Vec<i32> {
    v.as_array().map(|a| a.iter().map(|x| x.as_i64().unwrap_or(0) as i32).collect()).unwrap_or_default()
}

fn longs(v: &Value) -> Option<Vec<i64>> {
    v.as_array().map(|a| a.iter().map(|x| x.as_i64().unwrap_or(0)).collect())
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_owned()).collect()).unwrap_or_default()
}

fn usizes(v: &Value) -> Vec<usize> {
    ints(v).into_iter().map(|i| i as usize).collect()
}

fn config_of(header: &Value) -> Result<EnvConfig, String> {
    let c = &header["config"];
    let int = |k: &str| c[k].as_i64().map(|v| v as i32).ok_or(format!("config.{k}"));
    Ok(EnvConfig {
        decision_ticks: int("decision_ticks")?,
        level: int("level")?,
        tower_level: int("tower_level")?,
        max_ticks: int("max_ticks")?,
        mask_version: int("mask_version")?,
        ..EnvConfig::default()
    })
}

fn setups(v: &Value) -> Option<Vec<Option<SideSetup>>> {
    v.as_array().map(|a| {
        a.iter()
            .map(|s| {
                s.as_object().map(|_| SideSetup {
                    towers: s["towers"].as_str().unwrap_or("").to_owned(),
                    king_level: s["king_level"].as_i64().unwrap_or(0) as i32,
                    tower_level: s["tower_level"].as_i64().unwrap_or(0) as i32,
                    card_levels: ints(&s["card_levels"]),
                })
            })
            .collect()
    })
}

/// Replays `file` on `threads` threads, up to op `stop` (all ops when None).
fn replay(
    tables: &Arc<GameTables>,
    root: &Path,
    file: &Path,
    threads: usize,
    stop: Option<usize>,
) -> Result<(VecEnv, Report), String> {
    let reader = BufReader::new(File::open(file).map_err(|e| format!("{}: {e}", file.display()))?);
    let mut lines = reader.lines();
    let header: Value = serde_json::from_str(&lines.next().ok_or("an empty scenario")?.map_err(|e| e.to_string())?)
        .map_err(|e| format!("header: {e}"))?;
    let count = header["count"].as_u64().ok_or("header.count")? as usize;
    let shared = Shared::new(tables.clone(), config_of(&header)?)?;
    let mut vec = VecEnv::new(shared, count, threads)?;
    let ours: Value = serde_json::from_str(&vec.metadata_json()).map_err(|e| e.to_string())?;
    let mut report = Report { ops: 0, first_diff: None };
    for key in ["schema", "mask_version", "id_version", "config", "vocabulary"] {
        if ours[key] != header["metadata"][key] {
            report.first_diff = Some(format!("metadata.{key} differs"));
            return Ok((vec, report));
        }
    }
    for (n, line) in lines.enumerate() {
        if stop.is_some_and(|s| n > s) {
            break;
        }
        let op: Value = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| format!("op {n}: {e}"))?;
        let name = op["op"].as_str().unwrap_or("?").to_owned();
        let diff = apply(&mut vec, root, &op).map_err(|e| format!("op {n} ({name}): {e}"))?;
        report.ops += 1;
        let diff = diff.or_else(|| op.get("after").and_then(|after| compare(&vec, after)));
        if let Some(diff) = diff {
            report.first_diff = Some(format!("op {n} ({name}): {diff}"));
            break;
        }
    }
    Ok((vec, report))
}

pub fn check(tables: &Arc<GameTables>, root: &Path, file: &Path, threads: usize) -> Result<Report, String> {
    replay(tables, root, file, threads, None).map(|(_, r)| r)
}

/// Applies one op; a lookahead's mismatch comes back as `Some`.
fn apply(vec: &mut VecEnv, root: &Path, op: &Value) -> Result<Option<String>, String> {
    let count = vec.count();
    match op["op"].as_str().unwrap_or("") {
        "reset" => {
            let (deck0, deck1) = (strings(&op["deck0"]), strings(&op["deck1"]));
            let (slots0, slots1) = (op["slots0"].as_array().map(|_| ints(&op["slots0"])), op["slots1"].as_array().map(|_| ints(&op["slots1"])));
            let (setups0, setups1) = (setups(&op["setups0"]), setups(&op["setups1"]));
            let args = VecEnv::args_of(count, &deck0, &deck1, slots0.as_deref(), slots1.as_deref(), [setups0.as_deref(), setups1.as_deref()])?;
            vec.reset(&ints(&op["seeds"]), args)?;
        }
        "autoreset_seeds" => vec.set_autoreset_seeds(op["min"].as_i64().unwrap_or(0) as i32, op["max"].as_i64().unwrap_or(0) as i32)?,
        "step" => {
            vec.actions.copy_from_slice(&ints(&op["actions"]));
            vec.step()?;
        }
        "reset_env" => vec.reset_env(op["index"].as_u64().unwrap_or(0) as usize, op["seed"].as_i64().unwrap_or(0) as i32)?,
        "fork_from" => {
            let deal = ForkDeal {
                shuffles: longs(&op["shuffles"]),
                seeds: longs(&op["seeds"]),
                cards: op["cards"].as_array().map(|a| a.iter().map(strings).collect()),
                card_slots: op["card_slots"].as_array().map(|a| a.iter().map(ints).collect()),
            };
            let source = op["source_index"].as_u64().unwrap_or(0) as usize;
            vec.fork_from(None, source, op["seat"].as_i64().unwrap_or(-1) as i32, &usizes(&op["targets"]), &deal)?;
        }
        "lookahead_reseed" => vec.set_lookahead_reseed(op["seed"].as_i64()),
        "lookahead" => {
            let horizon = op["horizon"].as_i64().unwrap_or(1) as i32;
            let rows = vec.lookahead(&usizes(&op["indices"]), &ints(&op["seats"]), &ints(&op["actions"]), horizon)?;
            let stride = SEAT_INTS + INFO_INTS;
            let want = strings(&op["out"]);
            let faults = ints(&op["faults"]);
            for (r, row) in rows.chunks(stride).enumerate() {
                let fault = row[SEAT_INTS + crsim_env::schema::I_FAULT];
                if faults.get(r) != Some(&fault) {
                    return Ok(Some(format!("request {r}: fault {fault}, reference {:?}", faults.get(r))));
                }
                if want.get(r).map(String::as_str) != Some(&fnv_ints(row)) {
                    return Ok(Some(format!("request {r}: its row differs (fault {fault})")));
                }
            }
        }
        "start_from_replays" => {
            let texts: Vec<String> = strings(&op["replays"])
                .iter()
                .map(|p| std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}")))
                .collect::<Result<_, _>>()?;
            let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
            vec.start_from_replays(&usizes(&op["indices"]), &refs, &ints(&op["ticks"])).map_err(|e| e.message().to_owned())?;
        }
        other => return Err(format!("an op named {other}")),
    }
    Ok(None)
}

fn compare(vec: &VecEnv, after: &Value) -> Option<String> {
    let (s, a) = (SEAT_INTS, ACTIONS as usize);
    for i in 0..vec.count() {
        for seat in 0..2 {
            let at = (2 * i + seat) * s;
            if after["obs"][i][seat].as_str() != Some(&fnv_ints(&vec.obs[at..at + s])) {
                return Some(format!("env {i} seat {seat}: observation differs"));
            }
            let at = (2 * i + seat) * a;
            if after["masks"][i][seat].as_str() != Some(&fnv(vec.masks[at..at + a].iter().copied())) {
                return Some(format!("env {i} seat {seat}: mask differs"));
            }
            let bits = vec.rewards[2 * i + seat].to_bits() as i32;
            if after["rewards"][i][seat].as_i64() != Some(i64::from(bits)) {
                return Some(format!("env {i} seat {seat}: reward {}, reference bits {}", vec.rewards[2 * i + seat], after["rewards"][i][seat]));
            }
        }
        let info = &vec.infos[i * INFO_INTS..(i + 1) * INFO_INTS];
        if ints(&after["infos"][i]) != info {
            return Some(format!("env {i}: info {info:?}, reference {}", after["infos"][i]));
        }
        if after["dones"][i].as_i64() != Some(i64::from(vec.dones[i])) {
            return Some(format!("env {i}: done {}, reference {}", vec.dones[i], after["dones"][i]));
        }
    }
    None
}

/// The full arrays after op `op`, for a field diff against the reference dump.
pub fn dump(tables: &Arc<GameTables>, root: &Path, file: &Path, op: usize, out: &Path) -> Result<(), String> {
    let (vec, report) = replay(tables, root, file, 1, Some(op))?;
    if let Some(diff) = &report.first_diff {
        eprintln!("crsim-envref: stopped early: {diff}");
    }
    let n = vec.count();
    let (s, a) = (2 * SEAT_INTS, 2 * ACTIONS as usize);
    let doc = json!({
        "op": report.ops.saturating_sub(1),
        "obs": (0..n).map(|i| vec.obs[i * s..(i + 1) * s].to_vec()).collect::<Vec<_>>(),
        "masks": (0..n).map(|i| vec.masks[i * a..(i + 1) * a].to_vec()).collect::<Vec<_>>(),
        "rewards": (0..n).map(|i| vec.rewards[2 * i..2 * i + 2].to_vec()).collect::<Vec<_>>(),
        "infos": (0..n).map(|i| vec.infos[i * INFO_INTS..(i + 1) * INFO_INTS].to_vec()).collect::<Vec<_>>(),
        "dones": vec.dones.clone(),
    });
    std::fs::write(out, doc.to_string()).map_err(|e| format!("{}: {e}", out.display()))
}
