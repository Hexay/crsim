//! The Goblinstein ability's run on its following area effect: connecting, waiting on the cast,
//! casting and the tether with its damage passes, and the end as either side leaves.

use crate::battle::action::action_ref::ActionRef;
use crate::battle::action::battle_action::Action;
use crate::battle::action::goblinstein_ability::GoblinsteinAbilityColumns;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::{character_entity, world_entity};
use crate::pathfinding::combat::level_scaling;
use crate::pathfinding::combat::scaling_globals::ScalingGlobals;
use crate::pathfinding::combat::scaling_mode::ScalingMode;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::grid_entity_state;
use crate::pathfinding::index::segment_tests;

const CONNECTING: i32 = 0;
const WAITING: i32 = 1;
const CASTING: i32 = 2;
const TETHERING: i32 = 3;
const STEP_MS: i32 = 50;

/// The world is the `w` every method takes.
#[derive(Clone, Debug, Default)]
pub struct GoblinsteinRun {
    /// The GoblinsteinAbility action.
    pub ability: ActionRef,
    /// The AreaEffectEntity owner.
    pub owner: EntityRef,
    pub state: i32,
    pub connected: Option<EntityRef>,
    pub death_area_made: bool,
    pub remaining_ms: i32,
    /// -1 until set (`new` sets it).
    pub hit_timer_ms: i32,
    /// -1 until set.
    pub action_timer_ms: i32,
    pub actioned: Vec<i32>,
}

impl GoblinsteinRun {
    pub fn new(ability: ActionRef, owner: EntityRef) -> Self {
        GoblinsteinRun {
            ability,
            owner,
            state: CONNECTING,
            connected: None,
            death_area_made: false,
            remaining_ms: 0,
            hit_timer_ms: -1,
            action_timer_ms: -1,
            actioned: Vec::new(),
        }
    }

    fn name(&self, w: &BattleWorld) -> String {
        w.tree(self.ability.tree).get(self.ability.id).name().to_owned()
    }

    fn columns(&self, w: &BattleWorld) -> GoblinsteinAbilityColumns {
        let tree = w.tree(self.ability.tree);
        let Action::GoblinsteinAbility(a) = tree.get(tree.resolve(self.ability.id)) else {
            panic!("a GoblinsteinAbility action");
        };
        a.columns.clone()
    }

    pub fn update(&mut self, w: &mut BattleWorld, holder: EntityRef, serial: u32) {
        let follow = w.aoe(self.owner).follow;
        let Some(follow) = follow else {
            panic!("{} steps on an area effect that follows none", self.name(w));
        };
        let owner_id = w.base_id(self.owner);
        match self.state {
            CONNECTING => {
                let head = if w.as_ch(follow).is_some() {
                    character_entity::chain_head(w, follow)
                } else {
                    None
                };
                self.connected = match head {
                    Some(h) if h == follow => w.ch(h).chain_next,
                    other => other,
                };
                self.state = WAITING;
                let connected = self.connected.map(|c| w.base_id(c));
                w.events.goblinstein_connected(w.tick, owner_id, connected);
            }
            WAITING => {
                if self.casting(w, follow) {
                    self.hit_timer_ms = -1;
                    self.action_timer_ms = -1;
                    self.state = CASTING;
                    w.events.goblinstein_stepped(w.tick, owner_id, "cast_seen");
                }
            }
            CASTING => {
                if !self.casting(w, follow) {
                    self.remaining_ms = self.columns(w).tether_duration_ms;
                    self.state = TETHERING;
                    let step = format!("tether_start {}", self.remaining_ms);
                    w.events.goblinstein_stepped(w.tick, owner_id, &step);
                }
            }
            _ => {
                self.tether_update(w, holder, serial);
                if self.remaining_ms >= 1 {
                    let before = self.remaining_ms;
                    self.remaining_ms -= STEP_MS;
                    if before <= STEP_MS {
                        self.state = WAITING;
                        w.events.goblinstein_stepped(w.tick, owner_id, "tether_end");
                    }
                }
            }
        }
    }

    fn casting(&self, w: &BattleWorld, follow: EntityRef) -> bool {
        if w.as_ch(follow).is_none() {
            // Gotcha: the reference names the host by class@hash; the class name stands in.
            crate::refuse!(
                "{} waits on {}, which is not a character, not modelled",
                self.name(w),
                w.slot(follow).class_name()
            );
        }
        w.we(follow).view.state == grid_entity_state::CASTING
    }

    fn tether_update(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        let columns = self.columns(w);
        if self.hit_timer_ms < 0 && self.action_timer_ms < 0 {
            w.tether_activation(self.owner, self.owner, columns.on_tether_activation_action.as_deref());
            if let Some(connected) = self.connected {
                w.tether_activation(
                    self.owner,
                    connected,
                    columns.on_tether_activation_action_on_connected_unit.as_deref(),
                );
            }
        }
        let mut hit = self.hit_timer_ms;
        if hit < 0 || hit >= columns.tether_hit_interval_ms {
            self.damage_pass(w, &columns);
            hit = 0;
        }
        let mut act = self.action_timer_ms;
        if act < 0 || act >= columns.tether_hit_action_interval_ms {
            act = 0;
            self.actioned.clear();
        }
        self.hit_timer_ms = hit + STEP_MS;
        self.action_timer_ms = act + STEP_MS;
    }

    fn damage_pass(&mut self, w: &mut BattleWorld, columns: &GoblinsteinAbilityColumns) {
        let Some(connected) = self.connected else {
            return;
        };
        let owner = self.owner;
        // The doctor's level at the pass (the Goblinstein tether level).
        let level = match w.aoe(owner).follow.filter(|&f| w.as_ch(f).is_some()) {
            Some(doctor) => w.we(doctor).packed_level,
            None => w.aoe(owner).packed_level,
        };
        let damage = self.scaled(w, columns.tether_damage, level);
        let crown_damage = self.scaled(
            w,
            if columns.tether_crown_tower_damage != 0 {
                columns.tether_crown_tower_damage
            } else {
                columns.tether_damage
            },
            level,
        );
        let ax = w.aoe(owner).x;
        let ay = w.aoe(owner).y;
        let (bx, by) = if let Some(area) = w.as_aoe(connected) {
            (area.x, area.y)
        } else {
            let view = &w.we(connected).view;
            (view.x, view.y)
        };
        let found = w.segment_query(
            owner,
            ax,
            ay,
            bx,
            by,
            columns.tether_width,
            columns.tether_damage_targets.as_deref(),
        );
        let ids = found.as_ref().map(|f| f.iter().map(|&e| w.base_id(e)).collect::<Vec<_>>());
        let owner_id = w.base_id(owner);
        w.events.tether_damage_pass(w.tick, owner_id, ax, ay, bx, by, ids.as_deref());
        let Some(found) = found else {
            return;
        };
        for target in found {
            if world_entity::untouchable_dash(w, target, true) || w.we(target).hit_points.is_none() {
                continue;
            }
            let amount = if w.we(target).target_view.crown_tower_target { crown_damage } else { damage };
            if amount >= 1 {
                let ox = w.we(target).view.x;
                let oy = w.we(target).view.y;
                let nearest = segment_tests::nearest_point(ax, ay, bx, by, ox, oy);
                // The direction's second part takes the object's x as well, as the game's does.
                w.hits.tether_hit(owner, target, amount, nearest[0] - ox, nearest[1] - ox);
            }
            let Some(row) = &columns.tether_hit_action else {
                continue;
            };
            if columns.tether_hit_action_interval_ms != columns.tether_hit_interval_ms {
                let id = w.base_id(target);
                if self.actioned.contains(&id) {
                    continue;
                }
                self.actioned.push(id);
            }
            w.tether_hit_action(owner, target, row);
        }
    }

    fn scaled(&self, w: &BattleWorld, value: i32, level: i32) -> i32 {
        level_scaling::scale(
            &ScalingGlobals::standard(),
            value,
            level,
            ScalingMode::CardDamage,
            Some(&w.aoe(self.owner).data.rarity),
        )
    }

    pub fn object_left(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32, left_id: i32) {
        let Some(left) = self.connected else {
            return;
        };
        if w.base_id(left) != left_id {
            return;
        }
        self.connected = None;
        let row = self.columns(w).death_area_effect;
        let Some(row) = row.filter(|_| !self.death_area_made) else {
            return;
        };
        let x = w.we(left).view.x;
        let y = w.we(left).view.y;
        let death_area = w.goblinstein_death_area(self.owner, &row, x, y);
        self.connected = Some(death_area);
        self.death_area_made = true;
        let (owner_id, left_id, death_id) = (w.base_id(self.owner), w.base_id(left), w.base_id(death_area));
        w.events.goblinstein_death_area_made(w.tick, owner_id, left_id, death_id, x, y);
    }

    pub fn owner_leaving(&mut self, w: &mut BattleWorld, _holder: EntityRef, _serial: u32) {
        if self.death_area_made
            && let Some(death_area) = self.connected
            && w.as_aoe(death_area).is_some()
        {
            // The countdown goes to 0, not to the end's -1.
            w.aoe_mut(death_area).zero_countdown();
            self.connected = None;
            let (owner_id, death_id) = (w.base_id(self.owner), w.base_id(death_area));
            w.events.goblinstein_death_area_ended(w.tick, owner_id, death_id);
        }
    }
}
