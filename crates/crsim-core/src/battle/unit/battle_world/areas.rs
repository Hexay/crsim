//! Area effect creation and spawning, action projectiles and the axe push.
//! Split: area_kinds.rs holds actionProjectile's body and readsLaunchTarget.

use super::{BattleWorld, PARENTLESS_PATHS};
use crate::battle::action::functions::IntSupplier;
use crate::battle::data::client_17_456;
use crate::battle::entity_holder;
use crate::battle::replay::npc_deck::bracket_list;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::combat::packed_level;
use crate::pathfinding::grid_entities::EntityRef;

impl BattleWorld {
    #[allow(clippy::too_many_arguments)]
    pub fn create_area_effect(
        &mut self,
        row: &str,
        x: i32,
        y: i32,
        side: i32,
        packed_level: i32,
        name: Option<&str>,
        how: &str,
        source: &str,
    ) -> EntityRef {
        self.create_area_effect_parented(row, x, y, side, packed_level, name, how, source, None, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_area_effect_unsourced(
        &mut self,
        row: &str,
        x: i32,
        y: i32,
        side: i32,
        packed_level: i32,
        name: Option<&str>,
        how: &str,
    ) -> EntityRef {
        self.create_area_effect_any(row, x, y, side, packed_level, name, how, None, None, None)
    }

    /// `create_area_effect_any` with a non-null source.
    #[allow(clippy::too_many_arguments)]
    pub fn create_area_effect_parented(
        &mut self,
        row: &str,
        x: i32,
        y: i32,
        side: i32,
        packed_level: i32,
        name: Option<&str>,
        how: &str,
        source: &str,
        parent: Option<EntityRef>,
        follow: Option<EntityRef>,
    ) -> EntityRef {
        self.create_area_effect_any(row, x, y, side, packed_level, name, how, Some(source), parent, follow)
    }

    #[allow(clippy::too_many_arguments)]
    fn create_area_effect_any(
        &mut self,
        row: &str,
        x: i32,
        y: i32,
        side: i32,
        packed_level: i32,
        name: Option<&str>,
        how: &str,
        source: Option<&str>,
        parent: Option<EntityRef>,
        follow: Option<EntityRef>,
    ) -> EntityRef {
        let data = thrown(self.records().area_effect(row));
        if !data.unmodelled_columns.is_empty() {
            crate::refuse!(
                "the area effect {row} sets columns not modelled: {}",
                bracket_list(&data.unmodelled_columns)
            );
        }
        if data.on_hit_action.is_some()
            && !data.filter_hits
            && !data.cloning
            && how != "action"
            && how != "resetable"
        {
            crate::refuse!(
                "the area effect {row} has a hit action and was not made by an action, which is not modelled"
            );
        }
        // 17.456: a cast spawns as an ability does (crafts MEH/MFF, Graveyard_crazy_2).
        let casts_spawn = how == "cast" && client_17_456::plays(self.records().tables().version());
        // 17.456: the starting action's run pass precedes the spawner's post-hook (0x12b2cf0; TriWizardSpawn).
        let starts_and_spawns = data.on_starting_action.is_some() && !casts_spawn;
        if data.spawn_character.is_some()
            && ((how != "ability" && !casts_spawn)
                || data.damage != 0
                || data.buff.is_some()
                || data.on_hit_action.is_some()
                || data.projectile.is_some()
                || data.spawn_area_effect_object.is_some()
                || starts_and_spawns
                || data.on_life_time_end_action.is_some())
        {
            crate::refuse!(
                "the area effect {row} spawns characters and was not made by an ability, or hits, chains or runs an action too, which is not modelled"
            );
        }
        if data.follows_parent && !["action", "ability", "resetable", "flight"].contains(&how) {
            crate::refuse!(
                "the area effect {row} follows its parent and was not made by an action, which is not modelled"
            );
        }
        if data.link_to_instigator_life && parent.is_none() && !PARENTLESS_PATHS.contains(&how) {
            crate::refuse!(
                "the area effect {row} ends with its parent's life (LinkToInstigatorLife) and was made by the {how} path, which gives it no parent here, which is not modelled"
            );
        }
        if data.follows_target && how != "projectile" {
            crate::refuse!(
                "the area effect {row} follows a target and was not made by a projectile's impact, which is not modelled"
            );
        }
        if (data.follows_parent || data.follows_target) && data.spawn_area_effect_object.is_some() {
            crate::refuse!(
                "the area effect {row} follows its parent and chains an area effect, which is not modelled"
            );
        }
        // Following its projectile, the window passes every unit at any angle.
        if let Some(buff) = &data.buff
            && self.buff_data(buff).attracts()
            && self.buff_data(buff).attract_max_angle >= 1
            && how != "flight"
        {
            crate::refuse!(
                "the area effect {row} pulls only within an angle of its move, which is not modelled"
            );
        }
        if let Some(buff) = &data.buff {
            self.buff_data(buff);
        }
        if let Some(projectile) = &data.projectile {
            let launched = thrown(self.records().projectile(projectile));
            if !launched.unmodelled_columns.is_empty() {
                crate::refuse!(
                    "the area effect {row} launches {}, which sets columns its impact does not model: {}",
                    launched.name,
                    bracket_list(&launched.unmodelled_columns)
                );
            }
        }
        let packed = packed_level::pack(packed_level, &data.rarity);
        let area_effect =
            area_effect_entity::construct(self, data, side, x, y, packed, parent, follow);
        entity_holder::add(self, area_effect);
        let name = match name {
            Some(name) => name.to_owned(),
            None => format!("{row}_{}", self.base_id(area_effect)),
        };
        self.aoe_mut(area_effect).set_name(name);
        let (tick, id) = (self.tick(), self.base_id(area_effect));
        self.events.area_effect_created(tick, id, how, source);
        area_effect
    }

    /// The side an IsEnemy spawn takes: the opponent's (libg 0x1006fa4); 2v2 gives the enemy team's
    /// primary side.
    pub fn enemy_side(&self, side: i32) -> i32 {
        if self.team_vs_team() { (side & 1) ^ 1 } else { side ^ 1 }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_area_effect(
        &mut self,
        owner: EntityRef,
        action: &str,
        row: &str,
        source: EntityRef,
        offset_x: i32,
        offset_y: i32,
        phase: i32,
        enemy: bool,
    ) -> EntityRef {
        let (x, y) = (spawn_host::x(self, owner), spawn_host::y(self, owner));
        self.spawn_area_effect_at(owner, action, row, source, x, y, offset_x, offset_y, phase, enemy)
            .expect("a spawned area effect")
    }

    /// Always Some; kept an Option for WorldEntity's caller. `enemy` is the
    /// row's IsEnemy (libg ActionSpawn_execute 0x11c1b74 swaps the area effect to the opponent's side).
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_area_effect_at(
        &mut self,
        owner: EntityRef,
        action: &str,
        row: &str,
        source: EntityRef,
        x: i32,
        y: i32,
        offset_x: i32,
        offset_y: i32,
        phase: i32,
        enemy: bool,
    ) -> Option<EntityRef> {
        let ay = area_effect_entity::y_direction(spawn_host::side(self, owner)) * offset_y + y;
        let own_side = spawn_host::side(self, source);
        let source_side = if enemy { self.enemy_side(own_side) } else { own_side };
        let source_level = spawn_host::packed_level(self, source);
        let source_name = spawn_host::name(self, source);
        let follows = thrown(self.records().area_effect(row)).follows_parent;
        let area_effect = self.create_area_effect_parented(
            row,
            x + offset_x,
            ay,
            source_side,
            source_level,
            None,
            "action",
            &source_name,
            Some(source),
            if follows { Some(owner) } else { None },
        );
        let cast_id = spawn_host::cast_id(self, source);
        self.aoe_mut(area_effect).set_cast_id(cast_id);
        if source_is_clone(self, source) {
            self.aoe_mut(area_effect).mark_clone();
        }
        let tick = self.tick();
        let (owner_id, source_id, id) =
            (self.base_id(owner), self.base_id(source), self.base_id(area_effect));
        self.events.area_effect_spawned(tick, owner_id, action, phase, source_id, id);
        Some(area_effect)
    }

    /// With non-null aims; see `action_projectile_aimed`.
    #[allow(clippy::too_many_arguments)]
    pub fn action_projectile(
        &mut self,
        owner: EntityRef,
        action: &str,
        row: &str,
        start_height: i32,
        aim_x: &IntSupplier,
        aim_y: &IntSupplier,
        spawn_class: bool,
        from_context: bool,
        target_id: Option<i32>,
        start_offset: i32,
        phase: i32,
    ) {
        self.action_projectile_aimed(
            owner,
            action,
            row,
            start_height,
            Some(aim_x),
            Some(aim_y),
            spawn_class,
            from_context,
            target_id,
            start_offset,
            phase,
            [None, None],
        );
    }

    pub fn axe_push(
        &mut self,
        axe: EntityRef,
        target: EntityRef,
        x: i32,
        y: i32,
        distance: i32,
        hit_id: i32,
    ) {
        if self.as_ch(target).is_none() || !character_entity::movement_on(self, target) {
            return;
        }
        let tick = self.tick();
        let (axe_id, target_id) = (self.base_id(axe), self.base_id(target));
        self.events.axe_pushed(tick, axe_id, target_id, x, y, distance, hit_id);
        character_entity::pushed_from(self, target, x, y, distance);
    }
}

/// Whether `source` is a clone character or clone area effect.
fn source_is_clone(w: &BattleWorld, source: EntityRef) -> bool {
    w.as_ch(source).is_some_and(|c| c.clone) || w.as_aoe(source).is_some_and(|a| a.clone)
}
