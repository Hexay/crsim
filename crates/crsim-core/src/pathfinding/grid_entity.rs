//! The entity-level state grid routing, movement, targeting, the spatial index and the overlay read
//! and write about one thing on the arena. Every field is public; units are
//! game units (1000 a tile, 500 a cell) and milliseconds (50 a tick).

use super::entity_flags::EntityFlags;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridEntity {
    pub id: i32,
    pub name: String,
    pub side: i32,
    /// 5 for characters and crown towers.
    pub entity_type: i32,
    pub lane: i32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub height_offset: i32,
    pub dir_x: i32,
    pub dir_y: i32,
    pub prev_x: i32,
    pub prev_y: i32,
    pub prev_z: i32,
    pub state: i32,
    pub flags: i64,
    pub pending_flags: i64,
    pub flag_bits: &'static EntityFlags,
    pub collision_radius: i32,
    pub mass: i32,
    pub crown_tower: bool,
    pub building: bool,
    /// Whether the entity has a beside-building query; the answer is `GridEntities::beside_building_answer`.
    pub beside_building_query: bool,
    pub air: bool,
    pub occludes: bool,
    pub occluder: bool,
    pub moved_since_copy: bool,
    pub alive: bool,
    pub deploy_countdown: i32,
    pub delay: i32,
    pub movement_active: bool,
    pub movement_component: bool,
    pub attached: bool,
    pub clone: bool,
    pub block_countdown_ms: i32,
    pub king_candidate: i32,
    pub targetable: i32,
    pub squared_distance_reduction: i32,
    pub pending_damage_amount: i32,
    pub pending_damage_duration_ms: i32,
}

impl Default for GridEntity {
    fn default() -> Self {
        GridEntity {
            id: 0,
            name: String::new(),
            side: 0,
            entity_type: 5,
            lane: 0,
            x: 0,
            y: 0,
            z: 0,
            height_offset: 0,
            dir_x: 0,
            dir_y: 0,
            prev_x: 0,
            prev_y: 0,
            prev_z: 0,
            state: 0,
            flags: 0,
            pending_flags: 0,
            flag_bits: &EntityFlags::NONE,
            collision_radius: 0,
            mass: 0,
            crown_tower: false,
            building: false,
            beside_building_query: false,
            air: false,
            occludes: false,
            occluder: false,
            moved_since_copy: false,
            alive: true,
            deploy_countdown: 0,
            delay: 0,
            movement_active: false,
            movement_component: false,
            attached: false,
            clone: false,
            block_countdown_ms: 0,
            king_candidate: 0,
            targetable: 0,
            squared_distance_reduction: 0,
            pending_damage_amount: 0,
            pending_damage_duration_ms: 0,
        }
    }
}

impl GridEntity {
    pub fn occludes_cells(&self) -> bool {
        self.occludes || (self.occluder && (!self.movement_component || !self.moved_since_copy))
    }

    /// The live height the push and avoidance passes compare layers by.
    pub fn z_total(&self) -> i32 {
        self.z + self.height_offset
    }
}
