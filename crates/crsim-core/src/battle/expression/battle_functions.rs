//! The names of the battle's expression functions, their call ids and arities, matched without
//! regard to case. What each answers is the battle's to say.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: &'static str,
    pub id: i32,
    pub min_arguments: i32,
    pub max_arguments: i32,
}

const fn e(name: &'static str, id: i32, min_arguments: i32, max_arguments: i32) -> Entry {
    Entry {
        name,
        id,
        min_arguments,
        max_arguments,
    }
}

/// Every function, in id order. `scale` is 17.456's (Miner_crazy_3); its native id is not established.
pub const ALL: [Entry; 61] = [
    e("x", 0, 0, 0),
    e("y", 1, 0, 0),
    e("team_index", 2, 0, 0),
    e("hp", 3, 0, 0),
    e("max_hp", 4, 0, 1),
    e("target_in_range", 5, 1, 1),
    e("target_hp", 6, 0, 0),
    e("target_max_hp", 7, 0, 1),
    e("target_is_ground", 8, 0, 0),
    e("is_moving", 9, 0, 0),
    e("hit_timer", 10, 0, 0),
    e("attack_count", 11, 0, 0),
    e("is_combat_enabled", 12, 0, 0),
    e("should_hide", 13, 0, 0),
    e("timeline_index", 14, 0, 0),
    e("timeline_current_ms", 15, 0, 0),
    e("timeline_total_ms", 16, 0, 0),
    e("is_damaged", 17, 0, 0),
    e("king_tower_damaged", 18, 0, 0),
    e("coop_king_tower_damaged", 19, 0, 0),
    e("tower_destroyed", 20, 0, 0),
    e("coop_tower_destroyed", 21, 0, 0),
    e("is_npc_battle", 22, 0, 0),
    e("is_npc_avatar", 23, 0, 0),
    e("random_chance", 24, 1, 1),
    e("rand", 25, 1, 1),
    e("set_context_to_aoe_follow_object", 26, 0, 0),
    e("timer", 27, 1, 1),
    e("team_y_direction", 28, 1, 1),
    e("has_data", 29, 1, 1),
    e("get_radius", 30, 0, 0),
    e("get_ping_pong_projectile_distance", 31, 0, 0),
    e("is_kamikazing", 32, 0, 0),
    e("is_clone", 33, 0, 0),
    e("get_speed", 34, 0, 0),
    e("is_active_or_secondary_champion", 35, 0, 0),
    e("map_width", 36, 0, 0),
    e("map_height", 37, 0, 0),
    e("map_tile_width", 38, 0, 0),
    e("map_tile_height", 39, 0, 0),
    e("is_deploying", 40, 0, 0),
    e("is_flying", 41, 0, 0),
    e("is_grounded", 42, 0, 0),
    e("is_champion", 43, 0, 0),
    e("has_crown_tower_in_range", 44, 1, 1),
    e("group_count", 45, 0, 0),
    e("target_is_crown_tower", 46, 0, 0),
    e("ability_charges_left", 47, 0, 0),
    e("is_valid_position", 48, 2, 2),
    e("is_dodging_damage", 49, 0, 0),
    e("is_crown_tower", 50, 0, 0),
    e("character_level", 51, 0, 0),
    e("is_enough_to_kill_target", 52, 1, 1),
    e("is_contained_by_circle", 53, 3, 3),
    e("collision_radius", 54, 0, 0),
    e("direction_offset_x", 55, 1, 1),
    e("direction_offset_y", 56, 1, 1),
    e("damage", 57, 0, 0),
    e("crown_tower_damage", 58, 0, 0),
    e("is_building", 59, 0, 0),
    e("scale", 60, 2, 2),
];

pub fn by_name(name: &str) -> Option<&'static Entry> {
    let lower = name.to_lowercase();
    ALL.iter().find(|entry| entry.name == lower)
}

/// Panics on an id outside the table.
pub fn by_id(id: i32) -> &'static Entry {
    &ALL[usize::try_from(id).expect("battle function id is negative")]
}

/// Panics on an unknown name (an argument error).
pub fn id(name: &str) -> i32 {
    match by_name(name) {
        Some(entry) => entry.id,
        None => panic!("no battle function {name}"),
    }
}
