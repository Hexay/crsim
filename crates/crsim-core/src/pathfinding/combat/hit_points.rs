//! The hit points of one entity: created at the maximum with both team pools full and no shield,
//! plus the lifetime decay and the dedupe ids (with their ticks) that have landed on it.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitPoints {
    pub hit_points: i32,
    pub maximum: i32,
    pub last_hit_heading: i32,
    team_pools: [i32; 2],
    pub shield: i32,
    pub shield_maximum: i32,
    /// Hundredths of a hit point each decay visit takes; 0 for no decay.
    pub decay_step: i32,
    /// Read-only outside this module: hundredths taken and not yet removed.
    pub decay_carry: i32,
    dedupe_ids: Vec<i32>,
    dedupe_ticks: Vec<i32>,
}

impl HitPoints {
    pub fn new(maximum: i32) -> Self {
        if maximum < 1 {
            panic!("hit points are created only when positive, got {maximum}");
        }
        HitPoints {
            hit_points: maximum,
            maximum,
            last_hit_heading: 0,
            team_pools: [maximum, maximum],
            shield: 0,
            shield_maximum: 0,
            decay_step: 0,
            decay_carry: 0,
            dedupe_ids: Vec::new(),
            dedupe_ticks: Vec::new(),
        }
    }

    /// Static `decayStep(int, int)`: the product wraps as the game's does.
    pub fn decay_step(maximum: i32, life_time_ms: i32) -> i32 {
        if life_time_ms < 1 {
            return 0;
        }
        maximum.wrapping_mul(100_000) / life_time_ms / 20
    }

    /// True when this step took the last hit point; it then leaves hit points and carry at 0.
    pub fn decay(&mut self) -> bool {
        self.decay_carry += self.decay_step;
        if self.decay_carry < 100 {
            return false;
        }
        let hundreds = self.decay_carry / 100;
        self.decay_carry -= hundreds * 100;
        self.hit_points -= hundreds;
        if self.hit_points > 0 {
            return false;
        }
        self.hit_points = 0;
        self.decay_carry = 0;
        true
    }

    pub fn end_decay(&mut self) {
        self.decay_step = 0;
        self.decay_carry = 0;
    }

    pub fn alive(&self) -> bool {
        self.hit_points > 0
    }

    /// Static `alive(HitPoints)`: true without a hit-points object.
    pub fn alive_of(hit_points: Option<&HitPoints>) -> bool {
        hit_points.is_none_or(HitPoints::alive)
    }

    pub fn removable(removal_requested: bool, hit_points: Option<&HitPoints>) -> bool {
        removal_requested || !Self::alive_of(hit_points)
    }

    pub fn team_pool(&self, team: i32) -> i32 {
        self.team_pools[team as usize]
    }

    pub fn set_team_pool(&mut self, team: i32, value: i32) {
        self.team_pools[team as usize] = value;
    }

    pub fn dedupe_ids(&self) -> &[i32] {
        &self.dedupe_ids
    }

    pub fn is_dedupe_listed(&self, dedupe_id: i32) -> bool {
        self.dedupe_ids.contains(&dedupe_id)
    }

    pub fn dedupe_tick(&self, dedupe_id: i32) -> i32 {
        let index = self.listed_index(dedupe_id);
        self.dedupe_ticks[index]
    }

    pub fn list_dedupe(&mut self, dedupe_id: i32, tick: i32) {
        self.dedupe_ids.push(dedupe_id);
        self.dedupe_ticks.push(tick);
    }

    pub fn refresh_dedupe(&mut self, dedupe_id: i32, tick: i32) {
        let index = self.listed_index(dedupe_id);
        self.dedupe_ticks[index] = tick;
    }

    /// Trades dedupe lists with `other`, leaving both hit point counts as they are.
    pub fn swap_dedupe(&mut self, other: &mut HitPoints) {
        std::mem::swap(&mut self.dedupe_ids, &mut other.dedupe_ids);
        std::mem::swap(&mut self.dedupe_ticks, &mut other.dedupe_ticks);
    }

    /// The id's index in the dedupe list. Panics on a miss.
    fn listed_index(&self, dedupe_id: i32) -> usize {
        match self.dedupe_ids.iter().position(|&id| id == dedupe_id) {
            Some(index) => index,
            None => panic!("dedupe id {dedupe_id} is not listed"),
        }
    }
}
