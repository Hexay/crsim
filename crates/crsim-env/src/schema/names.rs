//! The schema's name lists and scales: what the metadata exports.

use super::*;

pub const REFUSALS: [&str; 16] = [
    "NONE",
    "MATCH_OVER",
    "KING_DEAD",
    "NOT_IN_HAND",
    "START_COOLDOWN",
    "CARD_PENDING",
    "NOT_ENOUGH_ELIXIR",
    "NO_TILE",
    "NO_CHAMPION",
    "COOLDOWN",
    "NO_CHARGES",
    "NOT_CHAMPION",
    "ABILITY_PENDING",
    "CLONE",
    "FROZEN",
    "ABILITY_DISABLED",
];

/// By code: the giving's refusals, then MASKED (100) and NOT_MODELLED (101); gaps are None.
pub fn refusal_names() -> Vec<Option<&'static str>> {
    let mut names = vec![None; (REFUSAL_NOT_MODELLED + 1) as usize];
    for (code, name) in REFUSALS.iter().enumerate() {
        names[code] = Some(*name);
    }
    names[REFUSAL_MASKED as usize] = Some("MASKED");
    names[REFUSAL_NOT_MODELLED as usize] = Some("NOT_MODELLED");
    names
}

pub const FAULT_NAMES: [&str; 4] = ["none", "refusal", "bug", "env_bug"];

pub fn header_fields() -> Vec<String> {
    let mut names = vec!["reserved".to_owned(); HEADER_INTS];
    let mut set = |at: usize, name: &str| names[at] = name.to_owned();
    set(H_TICK, "tick");
    set(H_RESULT, "result");
    set(H_ELIXIR, "elixir");
    set(H_ELIXIR_RESERVED, "elixir_reserved");
    set(H_CROWNS, "crowns");
    set(H_CROWNS_ENEMY, "crowns_enemy");
    set(H_HAND_REFILL_MS, "hand_refill_ms");
    for k in 0..HAND_SLOTS as usize {
        set(H_HAND_CARD + k, "hand_card");
        set(H_HAND_COST + k, "hand_cost");
        set(H_HAND_PENDING + k, "hand_pending");
        set(H_HAND_FORM + k, "hand_form");
    }
    set(H_NEXT_CARD, "next_card");
    for k in 0..DECK_SIZE as usize {
        set(H_DECK + k, "deck");
        set(H_ENEMY_SEEN + k, "enemy_seen");
        set(H_DECK_SLOTS + k, "deck_slot");
        set(H_DECK_EVOLUTION + k, "deck_evolution");
        set(H_DECK_LEVEL + k, "deck_level");
        set(H_ENEMY_SEEN_EVOLUTION + k, "enemy_seen_evolution");
        set(H_ENEMY_SEEN_EVOLUTION_NEED + k, "enemy_seen_evolution_need");
    }
    let towers = ["own_king", "own_left", "own_right", "enemy_king", "enemy_left", "enemy_right"];
    for (t, tower) in towers.iter().enumerate() {
        set(H_TOWERS + 2 * t, &format!("{tower}_hp"));
        set(H_TOWERS + 2 * t + 1, &format!("{tower}_max_hp"));
    }
    set(H_ENTITY_COUNT, "entity_count");
    set(H_ENTITY_OVERFLOW, "entity_overflow");
    set(H_DECISION_TICKS, "decision_ticks");
    set(H_PLAY_DELAY_TICKS, "play_delay_ticks");
    set(H_SEAT, "seat");
    set(H_PENDING_COUNT, "pending_count");
    set(H_EPISODE_STEP, "episode_step");
    set(H_TIME_MS, "time_ms");
    set(H_SECTION, "section");
    set(H_SECTION_TYPE, "section_type");
    set(H_SECTION_LEFT_MS, "section_left_ms");
    set(H_FULL_BAR_MS, "full_bar_ms");
    set(H_OVERTIME, "overtime");
    set(H_PLAY_OPEN_IN_TICKS, "play_open_in_ticks");
    set(H_LAST_REFUSAL, "last_refusal");
    set(H_LAST_RUN_REFUSAL, "last_run_refusal");
    set(H_ILLEGAL, "illegal");
    let pending = ["pending_card", "pending_x", "pending_y", "pending_ticks"];
    rows(&mut set, H_PENDING, PENDING_ROWS, &pending);
    let ability = [
        "ability_champion",
        "ability_unit",
        "ability_state",
        "ability_cooldown_ms",
        "ability_charges",
        "ability_command_ticks",
    ];
    rows(&mut set, H_ABILITY, ABILITY_SLOTS, &ability);
    set(H_LAST_ABILITY_RUN_REFUSAL, "last_ability_run_refusal");
    set(H_ENEMY_PLAY_COUNT, "enemy_play_count");
    set(H_ENEMY_ELIXIR, "enemy_elixir");
    let play = [
        "enemy_play_card",
        "enemy_play_cast",
        "enemy_play_form",
        "enemy_play_ticks",
        "enemy_play_x",
        "enemy_play_y",
        "enemy_play_kind",
        "enemy_play_flags",
        "enemy_play_point_ticks",
    ];
    rows(&mut set, H_ENEMY_PLAYS, ENEMY_PLAY_ROWS, &play);
    for k in 0..QUEUE_SLOTS as usize {
        set(H_QUEUE + k, "queue");
    }
    names
}

fn rows(set: &mut impl FnMut(usize, &str), from: usize, count: i32, fields: &[&str]) {
    for r in 0..count as usize {
        for (f, name) in fields.iter().enumerate() {
            set(from + r * fields.len() + f, name);
        }
    }
}

pub fn entity_fields() -> Vec<String> {
    let mut names = vec![String::new(); ENTITY_INTS];
    let fixed = [
        (E_ID, "id"),
        (E_KIND, "kind"),
        (E_SIDE, "side"),
        (E_ROW, "row"),
        (E_X, "x"),
        (E_Y, "y"),
        (E_HP, "hp"),
        (E_MAX_HP, "max_hp"),
        (E_SHIELD, "shield"),
        (E_STATE, "state"),
        (E_FLAGS, "flags"),
        (E_LEVEL, "level"),
        (E_DX, "dx"),
        (E_DY, "dy"),
        (E_TARGET, "target"),
        (E_TARGET_X, "target_x"),
        (E_TARGET_Y, "target_y"),
        (E_DEPLOY_MS, "deploy_ms"),
        (E_ATTACK_MS, "attack_ms"),
        (E_LOAD_MS, "load_ms"),
        (E_SPEED_PERCENT, "speed_percent"),
        (E_HIT_SPEED_PERCENT, "hit_speed_percent"),
        (E_BUFF_COUNT, "buff_count"),
        (E_AIM_X, "aim_x"),
        (E_AIM_Y, "aim_y"),
        (E_TIME_LEFT_MS, "time_left_ms"),
        (E_RADIUS, "radius"),
        (E_ABILITY_TICKS, "ability_ticks"),
    ];
    for (at, name) in fixed {
        names[at] = name.to_owned();
    }
    for b in 0..BUFF_SLOTS {
        names[E_BUFFS + 2 * b] = format!("buff_{b}");
        names[E_BUFFS + 2 * b + 1] = format!("buff_ms_{b}");
    }
    names
}

pub const STATE_NAMES: [&str; 17] = [
    "standing",
    "moving",
    "attacking",
    "dashing",
    "deploying",
    "jumping",
    "spawn_pathfind",
    "ingame_pathfind",
    "clone_setup",
    "morphing",
    "casting",
    "waiting_to_deploy",
    "following_removed",
    "following_removed_building",
    "components_disabled",
    "route_following_alternate",
    "ability_follow_up",
];

/// Sorted by name, as the metadata's TreeMap writes them.
pub fn scales() -> [(&'static str, i32); 7] {
    [
        ("elixir_scale", MatchSide::SCALE),
        ("height_units", HEIGHT_UNITS),
        ("max_state", crsim_core::pathfinding::grid_entity_state::MAX_STATE),
        ("ms_per_tick", crsim_core::battle::battle::STEP_MS),
        ("percent", 100),
        ("tile_units", TILE_UNITS),
        ("width_units", WIDTH_UNITS),
    ]
}

pub const INFO_FIELDS: [&str; INFO_INTS] = [
    "tick",
    "episode_step",
    "winner",
    "crowns_0",
    "crowns_1",
    "fault",
    "reset",
    "illegal_0",
    "illegal_1",
    "truncated",
    "first_side",
    "not_modelled",
];

pub const PLAY_KIND_NAMES: [&str; 6] = ["none", "troop", "area", "launched", "thrown", "tunnel"];
pub const PLAY_FLAG_NAMES: [&str; 4] = ["card_shown", "point_shown", "mirror", "evolution_diamond"];
pub const FLAG_NAMES: [&str; 12] = [
    "alive",
    "hidden",
    "invisible",
    "underground",
    "air",
    "building",
    "king",
    "clone",
    "awake",
    "no_move",
    "no_attack",
    "charged",
];
