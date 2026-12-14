//! Princess and king towers, hidden reach and unit states.

use super::{BattleWorld, Slot};
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::unit::buff_data::BuffData;
use crate::battle::unit::world_entity::team;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_unit_state::GridUnitState;
use crate::pathfinding::target::reference_validator::TYPE_CONTACT;

const PARTNER_SIDES: std::ops::RangeInclusive<i32> = BattleWorld::PARTNER_SIDES;

impl BattleWorld {
    /// The 2v2 partners' sides; side `s` partners side `s - 2`.
    pub const PARTNER_SIDES: std::ops::RangeInclusive<i32> = 2..=3;
    /// Each 2v2 team's spell site between its kings (`cast_site`).
    pub const KING_TOWER_MIDDLE: &str = "KingTowerMiddle";

    pub fn princess_tower_count(&self, side: i32) -> i32 {
        let mut count = 0;
        for &entity in self.known.values() {
            if let Some(tower) = self.as_tower(entity)
                && tower.data().summoner_tower
                && tower.side() == side
            {
                count += 1;
            }
        }
        count
    }

    /// By team: in 2v2 both players' towers.
    pub fn princess_towers(&self, side: i32) -> Vec<EntityRef> {
        let of_team = team(side);
        let mut out = Vec::new();
        for &entity in self.holder.entities() {
            if let Some(tower) = self.as_tower(entity)
                && tower.data().summoner_tower
                && team(tower.side()) == of_team
            {
                out.push(entity);
            }
        }
        out
    }

    pub fn king_visit(&mut self, king: EntityRef) {
        let side = self.tower(king).side();
        if let Some(ladder) = &mut self.ladder {
            ladder.king_visit(side);
        }
    }

    pub fn king_tower(&mut self, side: i32) -> Option<EntityRef> {
        let remembered = side == 0 || side == 1;
        if remembered && let Some(king) = self.king_towers[side as usize] {
            return Some(king);
        }
        for &entity in self.holder.entities() {
            if let Some(tower) = self.as_tower(entity)
                && tower.data().king
                && tower.side() == side
            {
                if remembered {
                    self.king_towers[side as usize] = Some(entity);
                }
                return Some(entity);
            }
        }
        None
    }

    // Native-derived: 2v2 towers and map.
    /// True in a 2v2 (TvT) match.
    pub fn team_vs_team(&self) -> bool {
        self.ladder.as_ref().is_some_and(|ladder| ladder.is_team_vs_team())
    }

    // Native-derived: 2v2 towers and map.
    /// Where side `side`'s spells start: its king, or in 2v2 its team's KingTowerMiddle (123411
    /// tick 240: side 1's Fireball 4000000 starts one step from (9000,29000), not (11000,29000)).
    pub fn cast_site(&self, side: i32, king: EntityRef) -> EntityRef {
        // 2v2 Touchdown has no middle: its spells start at the player's own dummy king (native 052342 Rocket, Snowball).
        if !self.team_vs_team() || self.ladder.as_ref().and_then(LadderMatch::touchdown).is_some() {
            return king;
        }
        let of_team = team(side);
        self.team_middle(of_team)
            .unwrap_or_else(|| panic!("team {of_team} has no {} to cast from", Self::KING_TOWER_MIDDLE))
    }

    /// libg Battle_teamMiddle 0x10072d8: team `of_team`'s KingTowerMiddle, if the map has one.
    pub fn team_middle(&self, of_team: i32) -> Option<EntityRef> {
        self.holder.entities().iter().copied().find(|&entity| {
            self.as_tower(entity).is_some_and(|t| t.data().name == Self::KING_TOWER_MIDDLE && t.side() == of_team)
        })
    }

    /// libg GameObject_applyBuff 0x12beac4: a damage-free buff (no Damage, data +0xa0) on a 2v2 pool king also
    /// reaches its team's KingTowerMiddle (native 20261201-113852 t2725 Freeze, 20261201-110927 t3117).
    pub fn buff_middle(&mut self, king: EntityRef, buff: &BuffData) -> Option<EntityRef> {
        if !Self::damage_free(buff) || self.pool_mate(king).is_none() {
            return None;
        }
        let of_team = team(self.we(king).side());
        self.team_middle(of_team)
    }

    // Native-derived: 2v2 king hit points per team.
    /// The king holding a partner king's hit points: for a king of side 2 or 3 (only the 2v2
    /// arena spawns them) its team's primary king, the king of side `team(side)`; None otherwise.
    /// Damage, heals and kills on a partner king land on the primary's hit points instead.
    pub fn pool_king(&mut self, entity: EntityRef) -> Option<EntityRef> {
        let tower = self.as_tower(entity)?;
        let side = tower.side();
        if !tower.data().king || !PARTNER_SIDES.contains(&side) {
            return None;
        }
        self.king_tower(team(side))
    }

    /// `pool_king` without the king cache, for readers holding the world shared.
    pub fn pool_primary(&self, entity: EntityRef) -> Option<EntityRef> {
        let tower = self.as_tower(entity)?;
        if !tower.data().king || !PARTNER_SIDES.contains(&tower.side()) {
            return None;
        }
        let of_team = team(tower.side());
        self.holder.entities().iter().copied().find(|&e| self.as_tower(e).is_some_and(|k| k.data().king && k.side() == of_team))
    }

    // Native-derived: 2v2 king hit points per team.
    /// The partner king whose hit points a primary king (side 0 or 1) holds, if the arena has one.
    pub fn pool_partner(&mut self, primary: EntityRef) -> Option<EntityRef> {
        let tower = self.as_tower(primary)?;
        let side = tower.side();
        if !tower.data().king || !(0..=1).contains(&side) {
            return None;
        }
        self.king_tower(side + *PARTNER_SIDES.start())
    }

    // Native-derived: 2v2 area damage on the king pair.
    /// The primary king of the pool `entity` belongs to (either king of a 2v2 pair); None otherwise.
    pub fn pool_of(&mut self, entity: EntityRef) -> Option<EntityRef> {
        if !self.team_vs_team() {
            return None;
        }
        self.pool_king(entity).or_else(|| self.pool_partner(entity).map(|_| entity))
    }

    // Native-derived: 2v2 area damage on the king pair.
    /// The other king of the 2v2 pair `entity` belongs to; None otherwise.
    pub fn pool_mate(&mut self, entity: EntityRef) -> Option<EntityRef> {
        if !self.team_vs_team() {
            return None;
        }
        self.pool_king(entity).or_else(|| self.pool_partner(entity))
    }

    // Native-derived: 2v2 area damage on the king pair.
    /// A buff that deals no damage, which a 2v2 king shares with its mate.
    pub fn damage_free(buff: &BuffData) -> bool {
        buff.damage_free()
    }

    // Native-derived: 2v2 area damage on the king pair.
    /// `targets` plus each king mate and team middle a damage-free `buff` on them also reaches.
    pub fn with_buff_mates(&mut self, mut targets: Vec<EntityRef>, buff: &BuffData) -> Vec<EntityRef> {
        if !Self::damage_free(buff) {
            return targets;
        }
        for i in 0..targets.len() {
            let shared = [self.pool_mate(targets[i]), self.buff_middle(targets[i], buff)];
            for other in shared.into_iter().flatten() {
                if !targets.contains(&other) {
                    targets.push(other);
                }
            }
        }
        targets
    }

    // Native-derived: 2v2 dedupe on the king pair.
    /// Runs `hit` on the pool `primary` with the struck partner king's dedupe list in place of the
    /// primary's own: the pair pools hit points, but each king keeps the dedupe ids it was hit with.
    pub fn with_struck_dedupe<R>(
        &mut self,
        struck: EntityRef,
        primary: EntityRef,
        hit: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let swap = |w: &mut Self| {
            if let Some(mut own) = w.we_mut(struck).hit_points.take() {
                if let Some(pool) = w.we_mut(primary).hit_points.as_mut() {
                    own.swap_dedupe(pool);
                }
                w.we_mut(struck).hit_points = Some(own);
            }
        };
        swap(self);
        let result = hit(self);
        swap(self);
        result
    }

    // Native-derived: 2v2 king hit points per team.
    /// A fallen pool's partner king goes to 0 hit points in the same tick, with no death of its
    /// own (123411 tick 2828, 194856 tick 1592: both kings 0, both still listed).
    pub fn empty_pool_partner(&mut self, primary: EntityRef) {
        let Some(partner) = self.pool_partner(primary) else {
            return;
        };
        let entity = self.we_mut(partner);
        if let Some(hp) = entity.hit_points.as_mut() {
            hp.hit_points = 0;
        }
        // Gotcha: its holders then leave or keep it by the validator alone (targeting_host.rs avatar_count).
        entity.refresh_hit_points();
    }

    /// Only an area effect's own view is
    /// TYPE_CONTACT, so a projectile asker (a fresh KIND_PROJECTILE view) is never read. A missing
    /// asker is the caller's (`asker.is_some_and(..)`).
    pub fn reaches_hidden(&self, asker: EntityRef) -> bool {
        if matches!(self.slot(asker), Slot::Projectile(_) | Slot::ActionOwner(_))
            || self.grid(asker).entity_type != TYPE_CONTACT
        {
            return false;
        }
        for &entity in self.holder.entities() {
            if let Some(area) = self.as_aoe(entity)
                && area.asks(entity, asker)
            {
                return area.data.affects_hidden;
            }
        }
        false
    }

    pub fn unit_state_of(&self, view: EntityRef) -> Option<&GridUnitState> {
        match self.known.get(&view) {
            Some(&entity) => self.as_ch(entity).and_then(|c| c.unit.as_ref()),
            None => None,
        }
    }
}
