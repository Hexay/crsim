//! BattleWorld.castProjectiles, with the libg 17.456 cast (0x12c59ac) for the cases 16.635 lacks: a
//! random spread for a card other than Arrows, and a CustomFirstProjectile (augment spells).

use std::sync::Arc;

use super::{ARROWS, BattleWorld, DEFLECT_ARROWS_AS_WHOLE, THROWN_DEFAULT_RADIUS};
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::entity_holder;
use crate::battle::projectile::projectile_chain::ProjectileChain;
use crate::battle::projectile::projectile_data::ProjectileData;
use crate::battle::projectile::projectile_entity;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::math::fixed_math;

impl BattleWorld {
    /// A projectile row a card casts, refused when it sets columns its impact does not model.
    pub(super) fn cast_projectile_data(&self, card: &str, projectile: &str) -> Arc<ProjectileData> {
        let data = thrown(self.records().projectile(projectile));
        if !data.unmodelled_columns.is_empty() {
            crate::refuse!(
                "{} casts {}, which sets columns its impact does not model: [{}]",
                card,
                data.name,
                data.unmodelled_columns.join(", ")
            );
        }
        data
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cast_projectiles(
        &mut self,
        card: &DeployCard,
        data: &Arc<ProjectileData>,
        king: EntityRef,
        card_level: i32,
        side: i32,
        x: i32,
        y: i32,
        play: i32,
        cast_id: i32,
    ) -> Option<EntityRef> {
        let count = card.multiple_projectiles.max(1);
        let waves = card.projectile_waves.max(1);
        // Native 20261203-071751: Arrows2 (an augment of Arrows) draws the ring's 30, not the spread's 27.
        let arrows = card.name == ARROWS || card.base_card.as_deref() == Some(ARROWS);
        let ring = arrows && !DEFLECT_ARROWS_AS_WHOLE;
        let custom_first = card.custom_first_projectile.as_ref().map(|p| self.cast_projectile_data(&card.name, p));
        let radius = card.radius;
        let step_ring = if count > 1 { 360 / (count - 1) } else { 0 };
        let step_spread = 360 / count;
        let r90 = radius * 90 / 100;
        let r90sq = r90 * r90;
        let (kx, ky, king_collision) = {
            let k = self.we(self.cast_site(side, king));
            (k.view.x, k.view.y, k.data.collision_radius)
        };
        let height = 3 * king_collision;
        let mut base = 0;
        let mut first = None;
        for _wave in 0..waves {
            let mut delay = base;
            let chain = ring.then(|| self.new_projectile_chain(ProjectileChain::new(x, y, radius)));
            for i in 0..count {
                let data = if i == 0 { custom_first.as_ref().unwrap_or(data) } else { data };
                let mut vec = [0, 0];
                let mut rx = x;
                let mut ry = y;
                if i != 0 && ring {
                    vec = [radius - data.radius * 60 / 100, 0];
                    fixed_math::rotate1024(&mut vec, step_ring * (i - 1));
                    rx = vec[0] + x;
                    ry = vec[1] + y;
                }
                let mut tx = x;
                let mut ty = y;
                if ring {
                    vec = [0, data.radius * 60 / 100];
                    let turn = self.random.next(359, "BattleWorld.castProjectiles:2068");
                    fixed_math::rotate1024(&mut vec, turn);
                    vec[0] += rx - x;
                    vec[1] += ry - y;
                    if Self::length_squared(vec[0], vec[1]) > r90sq {
                        fixed_math::normalize(&mut vec, r90);
                    }
                    tx = vec[0] + x;
                    ty = vec[1] + y;
                } else if i != 0 {
                    // libg 0x12c5d00: the first lands on the point, the others in the outer three quarters of the
                    // radius, each a 360/count turn on.
                    let quarter = radius >> 2;
                    vec = [self.random.next(radius - quarter, "libg.castProjectiles:spread") + quarter, 0];
                    fixed_math::rotate1024(&mut vec, step_spread * i);
                    tx = vec[0] + x;
                    ty = vec[1] + y;
                }
                let projectile = self.spell_projectile(data, side);
                // The three cast branches differ only in the start point.
                let (sx, sy, sz) = if card.spell_as_deploy {
                    if data.spawn_projectile.is_none() {
                        crate::refuse!(
                            "{} is thrown without a projectile to spawn, which is not modelled",
                            card.name
                        );
                    }
                    let direction = if ky >= self.tile_map.height() * 250 { -1 } else { 1 };
                    let mut radius_or_default = king_collision;
                    radius_or_default =
                        if radius_or_default != 0 { radius_or_default } else { THROWN_DEFAULT_RADIUS };
                    (tx, ty - direction * data.min_distance, 5 * radius_or_default)
                } else if !card.spell() {
                    (tx, ty - 5 * king_collision, height)
                } else {
                    (kx + (vec[0] >> 2), vec[1] + ky, height)
                };
                projectile_entity::cast(
                    self, projectile, king, card_level, sx, sy, sz, tx, ty, delay, play,
                );
                self.proj_mut(projectile).cast_id = cast_id;
                entity_holder::add(self, projectile);
                self.registration_pass(projectile);
                if let Some(chain) = chain {
                    projectile_entity::join_chain(self, projectile, chain, rx, ry);
                }
                if first.is_none() {
                    first = Some(projectile);
                }
                delay += card.projectile_interval_ms;
            }
            base += card.projectile_wave_interval_ms;
        }
        first
    }
}
