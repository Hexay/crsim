//! The switch's ActionSpawn/ActionSpawnToLocation case, and Build.spawnAreaEffect,
//! spawnProjectile and spawn (SpawnRow).

use crsim_tables::JNode;

use super::spawn_reads::{AREA_EFFECT_LOCATION_READS, AREA_EFFECT_READS, PROJECTILE_READS, refuse_unread_spawn};
use super::{listed, spawned_binding};
use crate::battle::action::action_context::key;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::action_rows::fields::{bool, integer, row_name, sets, text};
use crate::battle::data::client_17_456;
use crate::battle::data::failure::{Built, Failure};
use crate::battle::spawn::spawn_area_effect::{Place, SpawnAreaEffect};
use crate::battle::spawn::spawn_characters::SpawnCharacters;
use crate::battle::spawn::spawn_projectile::SpawnProjectile;
use crate::battle::spawn::spawn_row::SpawnRow;

/// The columns that place a location row's area effect when it names no expression, in `Place` order.
const PLACE_COLUMNS: [&str; 6] = ["AbsoluteX", "AbsoluteY", "RelativeX", "RelativeY", "MirroredX", "MirroredY"];

impl Build<'_> {
    pub(in super::super) fn spawn_case(
        &mut self,
        name: &str,
        kind: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        match text(f, "SpawnType", "")?.as_str() {
            "BuffType" if kind == "ActionSpawn" => self.spawn_buff(name, shared, f),
            "AreaEffectType" => self.spawn_area_effect(name, kind, shared, f),
            "ProjectileType" => self.spawn_projectile(name, kind, shared, f),
            _ => {
                let spawn = self.spawn(name, kind, f)?;
                Ok(Action::SpawnCharacters(SpawnCharacters::new(shared, spawn)))
            }
        }
    }

    fn spawn_area_effect(
        &mut self,
        name: &str,
        kind: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let location = kind != "ActionSpawn";
        // A location row's point is its two expressions; one that leaves either out, or places by
        // an absolute or relative point, takes another of the location slots' paths.
        let owner_point = location
            && ![
                "AbsoluteX",
                "AbsoluteY",
                "RelativeX",
                "RelativeY",
                "MirroredX",
                "MirroredY",
                "XPositionExpression",
                "YPositionExpression",
            ]
            .iter()
            .any(|column| sets(f, column));
        let libg = client_17_456::plays(self.records().tables().version());
        // 17.456: without either expression the columns place it (libg 0x11c5314/0x11c540c).
        let placed = libg
            && location
            && !owner_point
            && !f.has_non_null("XPositionExpression")
            && !f.has_non_null("YPositionExpression");
        if location
            && !owner_point
            && !placed
            && (!f.has_non_null("XPositionExpression") || !f.has_non_null("YPositionExpression"))
        {
            return Err(Failure::unsupported(format!(
                "{name} spawns an area effect to a location without both position expressions, which is not modelled"
            )));
        }
        let mut read = if location {
            AREA_EFFECT_LOCATION_READS
        } else {
            AREA_EFFECT_READS
        }
        .to_vec();
        // 17.456 only (census parity): libg ActionSpawn_execute (0x11c1b74) reads SpawnTime (+0x104) for a buff spawn alone.
        if libg {
            read.extend(["SpawnTime", "IsEnemy"]);
        }
        if placed {
            read.extend(PLACE_COLUMNS);
        }
        refuse_unread_spawn(name, f, &read, "an area effect", libg)?;
        if !f.path("SpawnData").is_textual() {
            return Err(Failure::unsupported(format!(
                "{name} spawns an area effect written inline, which is not modelled"
            )));
        }
        let area_effect = text(f, "SpawnData", "")?;
        let unmodelled = &self.records().area_effect(&area_effect)?.unmodelled_columns;
        if !unmodelled.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} spawns {area_effect}, which sets columns not modelled: {}",
                listed(unmodelled)
            )));
        }
        let parent_go_as_source = bool(f, "ParentGOAsSource")?;
        let offset_x = integer(f, "OffsetX")?;
        let offset_y = integer(f, "OffsetY")?;
        let x = if location {
            self.expression(f.get("XPositionExpression"))?
        } else {
            None
        };
        let y = if location {
            self.expression(f.get("YPositionExpression"))?
        } else {
            None
        };
        let on_spawned = row_name(f.get("ActionToRunOnSpawned"));
        let share_context = bool(f, "ShareContext")?;
        let is_enemy = libg && bool(f, "IsEnemy")?;
        let place = if placed {
            let [ax, ay, rx, ry, mx, my] = PLACE_COLUMNS.map(|column| integer(f, column));
            Some(Place { absolute: [ax?, ay?], relative: [rx?, ry?], mirrored: [mx?, my?] })
        } else {
            None
        };
        Ok(Action::SpawnAreaEffect(SpawnAreaEffect::new(
            shared,
            area_effect,
            parent_go_as_source,
            offset_x,
            offset_y,
            x,
            y,
            on_spawned,
            share_context,
            is_enemy,
        )
        .with_place(place)))
    }

    fn spawn_projectile(
        &mut self,
        name: &str,
        kind: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let spawn_class = kind == "ActionSpawn";
        // 17.456 only (census parity): libg ActionSpawnToLocation's start getters (vt+0x148/0x150,
        // 0x11c5314/0x11c540c) read the position expressions; its z getter (0x11c5628) is 0.
        let libg = client_17_456::plays(self.records().tables().version());
        let location_start = !spawn_class && libg;
        let mut read = PROJECTILE_READS.to_vec();
        if location_start {
            read.extend(["XPositionExpression", "YPositionExpression"]);
        }
        refuse_unread_spawn(name, f, &read, "a projectile", libg)?;
        // 17.456 only (census parity): a Count of 1 is the one launch (BarbLogProjectile_crazy1, craft MEB).
        let one = libg && integer(f, "Count")? == 1;
        if f.has("Count") && !one {
            return Err(Failure::unsupported(format!(
                "{name} spawns a projectile and sets Count, which is not modelled"
            )));
        }
        // A row that names no context target keeps the existing aim, which reads no board.
        if !f.has_non_null("TargetFromContextName") && f.has("UseScratchBlackboard") {
            return Err(Failure::unsupported(format!(
                "{name} spawns a projectile and picks a board without a context name, not modelled"
            )));
        }
        let aim_x = self.expression(f.get("TargetExprX"))?;
        let aim_y = self.expression(f.get("TargetExprY"))?;
        if !f.path("SpawnData").is_textual() {
            return Err(Failure::unsupported(format!(
                "{name} spawns a projectile written inline, which is not modelled"
            )));
        }
        let projectile = text(f, "SpawnData", "")?;
        let start_height = integer(f, "StartPositionZOffset")?;
        let parent_go_as_source = bool(f, "ParentGOAsSource")?;
        let context_target_key = f
            .has_non_null("TargetFromContextName")
            .then(|| key(&f.path("TargetFromContextName").as_text()));
        let use_scratch = bool(f, "UseScratchBlackboard")?;
        let start_offset = integer(f, "ProjectileStartOffset")?;
        let start_x = if location_start { self.expression(f.get("XPositionExpression"))? } else { None };
        let start_y = if location_start { self.expression(f.get("YPositionExpression"))? } else { None };
        Ok(Action::SpawnProjectile(SpawnProjectile::new(
            shared,
            projectile,
            start_height,
            aim_x,
            aim_y,
            spawn_class,
            parent_go_as_source,
            context_target_key,
            use_scratch,
            start_offset,
        )
        .with_start(start_x, start_y)))
    }

    /// A character spawn row's columns; any other spawn type is refused.
    fn spawn(&mut self, name: &str, kind: &str, f: JNode<'_>) -> Built<SpawnRow> {
        let spawn_type = text(f, "SpawnType", "")?;
        if spawn_type != "CharacterType" {
            return Err(Failure::unsupported(format!(
                "{name} spawns {spawn_type}, which is not modelled"
            )));
        }
        // The projectile branch's columns and the context target, which this branch does not
        // follow; the two aim expressions are the projectile branch's alone, so they are not read.
        for column in [
            "StartPositionZOffset",
            "TargetFromContextName",
            "UseScratchBlackboard",
            "ProjectileStartOffset",
        ] {
            if f.has(column) {
                return Err(Failure::unsupported(format!(
                    "{name} spawns characters and sets {column}, which is not modelled"
                )));
            }
        }
        let to_location = kind == "ActionSpawnToLocation";
        let data = f
            .get("SpawnData")
            .expect("NullPointer: a character spawn without SpawnData");
        let mut row = SpawnRow::builder(self.records().unit(&data.as_text())?);
        row.to_location = to_location;
        row.spawn_radius = integer(f, "SpawnRadius")?;
        row.deploy_time_ms = integer(f, "DeployTime")?;
        row.use_deploy = bool(f, "UseDeploy")?;
        row.is_enemy = bool(f, "IsEnemy")?;
        row.is_spawn_const_priority = bool(f, "IsSpawnConstPriority")?;
        row.spawn_pushback = bool(f, "SpawnPushback")?;
        row.ignore_effects = bool(f, "IgnoreEffects")?;
        row.use_morph = bool(f, "UseMorph")?;
        row.add_to_source_group = bool(f, "AddToSourceGroup")?;
        row.spawn_as_clone = bool(f, "SpawnAsClone")?;
        row.inherit_prestige_from_parent = bool(f, "InheritPrestigeFromParent")?;
        row.parent_go_as_source = bool(f, "ParentGOAsSource")?;
        row.share_context = bool(f, "ShareContext")?;
        row.validate_placement_as_building = bool(f, "ValidatePlacementAsBuilding")?;
        row.action_to_run_on_spawned = self.action(f.get("ActionToRunOnSpawned"))?;
        // 17.456 rebuilds the subtree on each child (`spawning::on_spawned_action`); 16.635 keeps the refusal.
        if let Some(root) = row_name(f.get("ActionToRunOnSpawned"))
            && !client_17_456::plays(self.records().tables().version())
        {
            spawned_binding::refuse_binding_dependent(self.tables(), name, &root)?;
        }
        row.absolute_x = integer(f, "AbsoluteX")?;
        row.absolute_y = integer(f, "AbsoluteY")?;
        row.relative_x = integer(f, "RelativeX")?;
        row.relative_y = integer(f, "RelativeY")?;
        row.mirrored_x = integer(f, "MirroredX")?;
        row.mirrored_y = integer(f, "MirroredY")?;
        if client_17_456::plays(self.records().tables().version()) {
            row.offset_x = integer(f, "OffsetX")?;
            row.offset_y = integer(f, "OffsetY")?;
        }
        row.x_position_expression = self.expression(f.get("XPositionExpression"))?;
        row.y_position_expression = self.expression(f.get("YPositionExpression"))?;
        if f.has("Count") {
            row.count = integer(f, "Count")?;
        }
        if f.has("SpawnLevelIndex") {
            row.spawn_level_index = integer(f, "SpawnLevelIndex")?;
        }
        if f.has("IsDeathSpawn") {
            row.is_death_spawn = bool(f, "IsDeathSpawn")?;
        }
        Ok(row)
    }
}
