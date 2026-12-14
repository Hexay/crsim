//! crsim-route --scenario F --tables DIR --id ID --from T [--to T]
//! Debug aid: steps a replay scenario and, for each tick in FROM..=TO, prints one entity's position,
//! state, lane, reference, movement terms (route_dir, avoidance blend, push, work vector, target)
//! and route as (col,row) cells, goal first and next waypoint last.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use crsim_conform::smoke_run::build;
use crsim_core::battle::replay::replay_battle;
use crsim_core::battle::replay::scenario_shape::ScenarioShape;
use crsim_core::battle::unit::battle_world::BattleWorld;
use crsim_core::pathfinding::grid_entities::EntityRef;
use crsim_tables::battle::data::game_tables::GameTables;

const USAGE: &str = "usage: crsim-route --scenario F --tables DIR --id ID --from T [--to T]";

fn main() -> ExitCode {
    match main_result() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("crsim-route: {e}");
            ExitCode::from(2)
        }
    }
}

fn main_result() -> Result<(), String> {
    let mut options = BTreeMap::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let Some(flag) = arg.strip_prefix("--") else {
            return Err(format!("unexpected argument {arg}; {USAGE}"));
        };
        let value = args.next().ok_or_else(|| format!("--{flag} needs a value"))?;
        options.insert(flag.to_owned(), value);
    }
    let required = |k: &str| options.get(k).cloned().ok_or_else(|| format!("--{k} is required; {USAGE}"));
    let number = |k: &str| required(k)?.parse::<i32>().map_err(|e| format!("--{k}: {e}"));
    let tables = Arc::new(GameTables::load(&PathBuf::from(required("tables")?)).map_err(|e| format!("{e:?}"))?);
    let raw = std::fs::read(required("scenario")?).map_err(|e| e.to_string())?;
    let scenario: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let (id, from) = (number("id")?, number("from")?);
    let to = if options.contains_key("to") { number("to")? } else { from };
    let (mut battle, plan) = build(&scenario, &tables, ScenarioShape::of("replay").map_err(|e| e.message().to_owned())?, false)?;
    let mut checked = 0;
    while battle.battle.tick() <= to {
        let tick = battle.battle.tick();
        if tick >= from {
            println!("{}", describe(&battle.world, tick, id));
        }
        battle.step();
        checked = replay_battle::check_items(&battle, &plan, checked)
            .map_err(|e| format!("refused: {}", e.refusal().message()))?;
    }
    Ok(())
}

fn describe(w: &BattleWorld, tick: i32, id: i32) -> String {
    let Some(&e) = w.holder.entities().iter().find(|&&e| w.base_id(e) == id) else {
        return format!("{tick} {id}: not in the holder");
    };
    let view = &w.we(e).view;
    let reference = w.we(e).targeting.reference.map(|r: EntityRef| w.base_id(r));
    let head = format!(
        "{tick} {id} at ({},{}) state {} lane {} ref {reference:?}",
        view.x, view.y, view.state, view.lane
    );
    let Some(unit) = w.as_ch(e).and_then(|c| c.unit.as_ref()) else {
        return format!("{head} (no movement)");
    };
    let width = w.tile_map.width();
    let route = &unit.movement.route;
    let cells: Vec<String> =
        (0..route.size()).map(|i| route.get(i)).map(|n| format!("({},{})", n % width, n / width)).collect();
    let m = &unit.movement;
    format!(
        "{head} dir ({},{}) route_dir ({},{}) blend {} push ({},{})x{} work ({},{}) target ({},{}) pushback {} route [{}]",
        view.dir_x,
        view.dir_y,
        m.route_dir_x,
        m.route_dir_y,
        m.avoidance_blend,
        m.push_x,
        m.push_y,
        m.push_count,
        m.work_vector[0],
        m.work_vector[1],
        m.target_x,
        m.target_y,
        m.pushback_budget,
        cells.join(" ")
    )
}
