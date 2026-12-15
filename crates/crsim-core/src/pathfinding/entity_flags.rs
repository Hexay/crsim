//! Which bit of `GridEntity::flags` each game tag is: `1 << index` of its row in the battle's
//! game_tags table. `NONE` (an entity made outside a battle) gives every tag bit 0.

use crsim_tables::battle::data::game_table::GameTable;
use crsim_tables::battle::data::game_tables::GameTables;
use std::sync::Mutex;

macro_rules! entity_flags {
    ($($field:ident = $tag:literal),* $(,)?) => {
        pub const TAGS: &[&str] = &[$($tag),*];

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct EntityFlags {
            $($field: i64,)*
        }

        impl EntityFlags {
            pub const NONE: EntityFlags = EntityFlags { $($field: 0,)* };

            fn from_table(tags: Option<&GameTable>) -> EntityFlags {
                EntityFlags { $($field: bit(tags, $tag),)* }
            }

            $(pub fn $field(&self) -> i64 { self.$field })*
        }
    };
}

entity_flags! {
    dashing = "DASHING",
    charging = "CHARGING",
    attacking = "ATTACKING",
    no_move = "NO_MOVE",
    no_dash = "NO_DASH",
    no_attack = "NO_ATTACK",
    lock_target = "LOCK_TARGET",
    no_spawn_timer = "NO_SPAWNTIMER",
    no_check_collisions = "NO_CHECKCOLLISIONS",
    no_check_avoidance = "NO_CHECKAVOIDANCE",
    no_buffs = "NO_BUFFS",
    no_pushed_by_enemy = "NO_PUSHED_BY_ENEMY",
    inactive = "INACTIVE",
    activating = "ACTIVATING",
    has_shield = "HAS_SHIELD",
    hidden = "HIDDEN",
    ability_disabled = "ABILITY_DISABLED",
    building_death_spawn_find_location = "BUILDING_DEATH_SPAWN_FIND_LOCATION",
    ability_postponed = "ABILITY_POSTPONED",
    no_summon = "NO_SUMMON",
    no_special_attack = "NO_SPECIAL_ATTACK",
    has_capture = "HAS_CAPTURE",
    combat_disabled = "COMBAT_DISABLED",
    force_is_ground = "FORCE_IS_GROUND",
    no_pushback = "NO_PUSHBACK",
    no_damage = "NO_DAMAGE",
    no_giantbuffer_chef_enchantment = "NO_GIANTBUFFER_CHEF_ENCHANTMENT",
    force_is_air = "FORCE_IS_AIR",
    captured = "CAPTURED",
    disable_physical = "DISABLE_PHYSICAL_INTERACTIONS_WITH_OBJECTS",
    casting_ability = "CASTING_ABILITY",
    ability_casted = "ABILITY_CASTED",
    untargetable = "UNTARGETABLE",
    no_pushed_by_ally = "NO_PUSHED_BY_ALLY",
    avoidance_as_obstacle = "AVOIDANCE_AS_OBSTACLE",
    ability_cooldown_paused = "ABILITY_COOLDOWN_PAUSED",
    warp = "WARP",
    no_clone = "NO_CLONE",
    no_move_allow_attract = "NO_MOVE_ALLOW_ATTRACT",
    ignore_range_extension_to_keep_target = "IGNORE_RANGE_EXTENSION_TO_KEEP_TARGET",
    unkillable = "UNKILLABLE",
}

impl EntityFlags {
    /// Panics when the tables have no game_tags table
    /// or lack a tag the battle reads. Interned: every entity holds a pointer, not 41 words (one
    /// leaked value per distinct tag set, a handful per process).
    pub fn of(tables: &GameTables) -> &'static EntityFlags {
        static INTERNED: Mutex<Vec<&'static EntityFlags>> = Mutex::new(Vec::new());
        let tags = tables
            .table("game_tags")
            .unwrap_or_else(|e| panic!("{e}"));
        let bits = EntityFlags::from_table(Some(tags));
        let mut interned = INTERNED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&known) = interned.iter().find(|&&known| *known == bits) {
            return known;
        }
        let leaked: &'static EntityFlags = Box::leak(Box::new(bits));
        interned.push(leaked);
        leaked
    }

    pub fn keeps_targeting_off(&self) -> i64 {
        self.inactive | self.activating
    }
}

impl Default for EntityFlags {
    fn default() -> Self {
        EntityFlags::NONE
    }
}

fn bit(tags: Option<&GameTable>, name: &str) -> i64 {
    let Some(tags) = tags else {
        return 0;
    };
    assert!(
        tags.has(name),
        "the game tables have no game tag {name}, which the battle reads"
    );
    let index = tags.row(name).unwrap_or_else(|e| panic!("{e}")).index();
    1i64.wrapping_shl(index as u32)
}
