//! Pathfinding conformance: every route.jsonl.zst search replayed through grid_search_service::search and
//! held to the recorded result (route nodes, size, capacity, counters, remainingBudget). Live calls
//! each run on a grid restored from their snapshot with fresh buffers; a line's probes share one
//! restored grid and its buffers, in listed order.

mod common;
mod pathfinding_fixture_replay;

use std::sync::Arc;

use crsim_core::pathfinding::grid::cell_costs::CellCosts;
use crsim_core::pathfinding::grid::cell_grid::CellGrid;
use crsim_core::pathfinding::grid::grid_search_service;
use crsim_core::pathfinding::grid::route_search_result::RouteSearchResult;
use crsim_core::pathfinding::grid::tile_map::TileMap;
use pathfinding_fixture_replay::{Tally, flag, for_each_line, int, ints, manifest_count, text};
use serde_json::{Value, json};

/// The grid a snapshot records.
fn restore(s: &Value, tile_map: &Arc<TileMap>) -> CellGrid {
    let mut g = CellGrid::new(
        Arc::clone(tile_map),
        flag(s, "dynamicOcclusionsEnabled"),
        int(s, "buildingCost"),
    );
    assert_eq!([g.width, g.height], [int(s, "width"), int(s, "height")]);
    let dense = |pairs: &Value| {
        let mut out = vec![0; (g.width * g.height) as usize];
        for p in pairs.as_array().expect("sparse cells") {
            let [index, value] = ints(p)[..] else {
                panic!("cell pair {p}")
            };
            out[index as usize] = value;
        }
        out
    };
    g.current = dense(&s["current"]);
    g.previous = dense(&s["previous"]);
    let pair = |key: &str| -> [i32; 2] { ints(&s[key]).try_into().expect("two sides") };
    g.hash = pair("hash");
    g.changed = pair("changed");
    g.change_flags = pair("changeFlags");
    g.footprints = ints(&s["footprints"]);
    g.footprint_counter = int(s, "footprintCounter");
    g.active = int(s, "active");
    g
}

fn costs(c: &Value) -> CellCosts {
    CellCosts {
        water_cost: int(c, "waterCost"),
        blocked_cost: int(c, "blockedCost"),
        building_cost: int(c, "buildingCost"),
        default_cost: int(c, "defaultCost"),
        road_cost: int(c, "roadCost"),
        matching_road_cost: int(c, "matchingRoadCost"),
    }
}

fn search(grid: &mut CellGrid, call: &Value) -> RouteSearchResult {
    grid_search_service::search(
        grid,
        &costs(&call["costs"]),
        int(call, "state"),
        int(call, "lane"),
        flag(call, "waterPermission"),
        flag(call, "alternateWaterPermission"),
        int(call, "startCol"),
        int(call, "startRow"),
        int(call, "goalCol"),
        int(call, "goalRow"),
        int(call, "adjust"),
    )
}

/// A result in the fixture's `result` shape.
fn result_json(r: &RouteSearchResult) -> Value {
    json!({
        "route": {"nodes": r.route.to_array(), "size": r.route.size(), "capacity": r.route.capacity()},
        "counters": r.counters,
        "remainingBudget": r.remaining_budget,
    })
}

/// The fields of `got` that differ from `want`, e.g. `counters want [..] got [..]`.
fn differences(want: &Value, got: &Value) -> String {
    let field = |v: &Value, path: &str| v.pointer(path).cloned().unwrap_or(Value::Null);
    [
        "/route/nodes",
        "/route/size",
        "/route/capacity",
        "/counters",
        "/remainingBudget",
    ]
    .iter()
    .filter(|p| field(want, p) != field(got, p))
    .map(|p| format!("{p} want {} got {}", field(want, p), field(got, p)))
    .collect::<Vec<_>>()
    .join("; ")
}

fn call_inputs(call: &Value) -> Value {
    let mut c = call.clone();
    c.as_object_mut().expect("call").remove("result");
    c
}

struct Line<'a> {
    case: &'a str,
    tick: i32,
    grids: &'a [Value],
}

impl Line<'_> {
    fn grid(&self, call: &Value) -> &Value {
        let id = int(call, "gridId");
        let g = &self.grids[id as usize];
        assert_eq!(int(g, "gridId"), id, "grid table in gridId order");
        g
    }

    fn check(&self, tally: &mut Tally, kind: &str, n: usize, grid: &mut CellGrid, call: &Value) {
        let got = result_json(&search(grid, call));
        let want = &call["result"];
        tally.record(kind, &got == want, || {
            format!(
                "case {} tick {} {kind} #{n} {}\n    {}",
                self.case,
                self.tick,
                call_inputs(call),
                differences(want, &got)
            )
        });
    }
}

#[test]
fn route_searches_match_the_fixture() {
    if common::no_fixtures() {
        return;
    }
    let tile_map = Arc::new(TileMap::standard_1v1().clone());
    let mut tally = Tally::default();
    for_each_line("route.jsonl.zst", |line| {
        let l = Line {
            case: text(&line, "case"),
            tick: int(&line, "tick"),
            grids: line["grids"].as_array().expect("grids"),
        };
        for (n, call) in line["live"].as_array().expect("live").iter().enumerate() {
            let mut grid = restore(l.grid(call), &tile_map);
            l.check(&mut tally, "live", n, &mut grid, call);
        }
        let probes = line["probes"].as_array().expect("probes");
        let Some(first) = probes.first() else {
            return;
        };
        let mut grid = restore(l.grid(first), &tile_map);
        for (n, probe) in probes.iter().enumerate() {
            assert_eq!(int(probe, "gridId"), int(first, "gridId"), "one probe grid a line");
            let kind = format!("probe/{}", text(probe, "goalKind"));
            l.check(&mut tally, &kind, n, &mut grid, probe);
        }
    });
    tally.finish("route");
    assert_eq!(tally.total_of("live"), manifest_count("routeLive"));
    let probes = tally.total() - tally.total_of("live");
    assert_eq!(probes, manifest_count("routeProbe"));
}
