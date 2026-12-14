//! Pathfinding conformance: every spatial.jsonl.zst probe replayed on one SpatialIndex per sample, in the
//! recorded order (release after each but boxQuery; pool exhaustion last), and held to the recorded
//! answer list (ids in answer order, null for an empty pool).

mod common;
mod pathfinding_fixture_replay;

use crsim_core::pathfinding::grid_entities::{EntityRef, GridArena, GridEntities};
use crsim_core::pathfinding::grid_entity::GridEntity;
use crsim_core::pathfinding::index::segment_tests;
use crsim_core::pathfinding::index::spatial_index::{RESULT_LIST_POOL_SIZE, SpatialIndex};
use crsim_core::pathfinding::index::spatial_query::SpatialQuery;
use pathfinding_fixture_replay::{Tally, flag, for_each_line, id_list, int, manifest_count, text};
use serde_json::Value;

struct Sample {
    arena: GridArena,
    order: Vec<EntityRef>,
    index: SpatialIndex,
}

impl Sample {
    fn new(line: &Value) -> Self {
        let mut arena = GridArena::default();
        let mut order = Vec::new();
        for e in line["entities"].as_array().expect("entities") {
            order.push(arena.push(GridEntity {
                id: int(e, "id"),
                x: int(e, "x"),
                y: int(e, "y"),
                collision_radius: int(e, "collisionRadius"),
                entity_type: int(e, "type"),
                side: int(e, "side"),
                building: flag(e, "building"),
                crown_tower: flag(e, "crownTower"),
                movement_active: flag(e, "movementActive"),
                ..GridEntity::default()
            }));
        }
        let mut index = SpatialIndex::new(int(&line["arena"], "w"), int(&line["arena"], "h"));
        index.rebuild(&arena, &order);
        Sample {
            arena,
            order,
            index,
        }
    }

    fn by_id(&self, id: i32) -> EntityRef {
        *self
            .order
            .iter()
            .find(|&&e| self.arena.grid(e).id == id)
            .unwrap_or_else(|| panic!("no entity {id}"))
    }

    fn ids(&self, found: Option<&[EntityRef]>) -> Option<Vec<i32>> {
        found.map(|f| f.iter().map(|&e| self.arena.grid(e).id).collect())
    }

    /// The probe's team filter: null accepts all, else a team other than the excluded one.
    fn passes(&self, filter: &Value) -> impl Fn(EntityRef) -> bool + '_ {
        let exclude = (!filter.is_null()).then(|| int(filter, "excludeTeam"));
        move |e| exclude.is_none_or(|t| SpatialIndex::team(&self.arena, e) != t)
    }

    fn released(&self, found: Option<Vec<EntityRef>>) -> Value {
        let ids = self.ids(found.as_deref());
        self.index.release(found.as_deref());
        serde_json::json!(ids)
    }

    /// The answer in the recorded shape: `result`, or `results` for the pool exhaustion.
    fn answer(&self, p: &Value) -> Value {
        let (a, i) = (&self.arena, &self.index);
        match text(p, "op") {
            "query" => {
                let q = &p["query"];
                self.released(i.query(
                    a,
                    SpatialQuery::new(
                        int(q, "x"),
                        int(q, "y"),
                        int(q, "radius"),
                        int(q, "halfHeight"),
                        flag(q, "kingsLast"),
                        flag(q, "buildingAware"),
                        int(q, "typeMask"),
                        int(q, "excludeTeam"),
                    ),
                ))
            }
            "centreQuery" => self.released(i.centre_query(
                a,
                int(p, "x"),
                int(p, "y"),
                int(p, "radius"),
                self.passes(&p["filter"]),
            )),
            "boxQuery" => {
                let found = i.box_query(
                    a,
                    int(p, "x"),
                    int(p, "y"),
                    int(p, "halfWidth"),
                    int(p, "halfHeight"),
                    self.passes(&p["filter"]),
                );
                serde_json::json!(self.ids(Some(&found)))
            }
            "segmentQuery" => self.released(self.segment(p)),
            "listQuery" => self.released(i.list_query(a, flag(p, "kingsLast"))),
            "poolExhaustion" => {
                let (x, y, r) = (int(p, "x"), int(p, "y"), int(p, "radius"));
                let all: Vec<Option<Vec<i32>>> = (0..=RESULT_LIST_POOL_SIZE)
                    .map(|_| self.ids(i.query(a, SpatialQuery::target_candidates(x, y, r)).as_deref()))
                    .collect();
                serde_json::json!(all)
            }
            op => panic!("unknown spatial op {op}"),
        }
    }

    /// a and b are the from/toward entities' positions, as the recording reads them.
    fn segment(&self, p: &Value) -> Option<Vec<EntityRef>> {
        let from = self.arena.grid(self.by_id(int(p, "fromId")));
        let toward = self.arena.grid(self.by_id(int(p, "towardId")));
        let (ax, ay, bx, by) = (from.x, from.y, toward.x, toward.y);
        assert_eq!(
            [ax, ay, bx, by],
            [int(p, "ax"), int(p, "ay"), int(p, "bx"), int(p, "by")],
            "segment ends are the entities' positions"
        );
        let width = int(p, "width");
        let team = self.passes(&p["filter"]);
        self.index.segment_query(ax, ay, bx, by, width, |e| {
            team(e) && segment_tests::within_segment(&self.arena, e, ax, ay, bx, by, width)
        })
    }
}

fn expected(p: &Value) -> Value {
    if text(p, "op") == "poolExhaustion" {
        let all: Vec<Option<Vec<i32>>> = p["results"]
            .as_array()
            .expect("results")
            .iter()
            .map(id_list)
            .collect();
        return serde_json::json!(all);
    }
    serde_json::json!(id_list(&p["result"]))
}

fn inputs(p: &Value) -> Value {
    let mut p = p.clone();
    let o = p.as_object_mut().expect("probe");
    o.remove("result");
    o.remove("results");
    p
}

#[test]
fn spatial_probes_match_the_fixture() {
    if common::no_fixtures() {
        return;
    }
    let mut tally = Tally::default();
    for_each_line("spatial.jsonl.zst", |line| {
        let sample = Sample::new(&line);
        for (n, p) in line["probes"].as_array().expect("probes").iter().enumerate() {
            let want = expected(p);
            let got = sample.answer(p);
            tally.record(text(p, "op"), got == want, || {
                format!(
                    "case {} tick {} probe #{n} {}\n    want {want}\n    got {got}",
                    text(&line, "case"),
                    int(&line, "tick"),
                    inputs(p)
                )
            });
        }
    });
    tally.finish("spatial");
    assert_eq!(tally.total(), manifest_count("spatial"), "probes replayed vs manifest");
}
