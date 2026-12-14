//! The HitQueries of `hitQueries()` (split from hits.rs).

use crate::battle::action::action_holder;
use crate::battle::projectile::projectile_launcher;
use crate::battle::unit::battle_world::BattleWorld;
use crate::battle::unit::character_entity;
use crate::pathfinding::grid_entities::{EntityRef, GridEntities};
use crate::pathfinding::grid_entity::GridEntity;
use crate::pathfinding::target::hit_queries::HitQueries;
use crate::pathfinding::target::target_view::{TargetView, TargetViews};
use crate::pathfinding::target::targeting_state::TargetingState;

use super::super::charge::{berserking, buff_on_damage, damage_area};
use super::super::{charge_progress, charged_damage, hit_allowed, hit_ended, reset_charge};
use super::super::{run_additional_attack_action, run_attack_action, run_attack_self_action, run_entry_action};
use super::{burst_attack_running, ghost_evo_running, hit_listener_runs, listened, snipe_running};

/// Its anonymous HitQueries; the arena is the world.
pub struct HitHost<'a> {
    pub w: &'a mut BattleWorld,
    pub me: EntityRef,
}

impl GridEntities for HitHost<'_> {
    fn grid(&self, entity: EntityRef) -> &GridEntity {
        self.w.grid(entity)
    }

    fn grid_mut(&mut self, entity: EntityRef) -> &mut GridEntity {
        self.w.grid_mut(entity)
    }

    fn beside_building_answer(&self, entity: EntityRef) -> bool {
        self.w.beside_building_answer(entity)
    }
}

impl TargetViews for HitHost<'_> {
    fn view(&self, entity: EntityRef) -> &TargetView {
        self.w.view(entity)
    }

    fn view_mut(&mut self, entity: EntityRef) -> &mut TargetView {
        self.w.view_mut(entity)
    }

    fn accepts_host(&self, entity: EntityRef, asker: Option<EntityRef>, area_query: bool) -> bool {
        self.w.accepts_host(entity, asker, area_query)
    }

    fn reference_stored(&mut self, t: &mut TargetingState, reference: Option<EntityRef>) {
        self.w.reference_stored(t, reference);
    }
}

impl HitQueries for HitHost<'_> {
    fn damage(&self) -> i32 {
        self.w.we(self.me).attack_damage()
    }

    fn step_pushback(&mut self, target: Option<EntityRef>) {
        let e = self.w.we(self.me);
        let pushback = e.step_melee_pushback();
        if pushback < 1 {
            return;
        }
        let Some(target) = target else {
            crate::refuse!(
                "{} hits an area with its attack sequence step's MeleePushback, not modelled",
                e.name()
            );
        };
        // The target's world handle is `target` itself.
        let movable = self.w.as_ch(target).is_some_and(|c| c.entity.has_movement_component());
        if movable {
            let e = self.w.we(self.me);
            let (x, y, all) = (e.view.x, e.view.y, e.step_melee_pushback_all());
            character_entity::pushed_by_step(self.w, target, x, y, pushback, all);
        }
    }

    fn charge_progress(&self) -> i32 {
        charge_progress(self.w, self.me)
    }

    fn charged_damage(&self) -> i32 {
        charged_damage(self.w, self.me)
    }

    fn reset_charge(&mut self) {
        reset_charge(self.w, self.me);
    }

    fn buff_on_damage(&mut self, target: Option<EntityRef>) {
        buff_on_damage(self.w, self.me, target);
    }

    fn hit_ended(&mut self) {
        hit_ended(self.w, self.me);
    }

    fn skips_end_of_discarded_hit(&self) -> bool {
        self.w.skip_kamikaze_on_discarded_hit
    }

    fn hit_allowed(&mut self) {
        hit_allowed(self.w, self.me);
    }

    fn attack_counted(&mut self) {
        let e = self.w.we_mut(self.me);
        e.attack_count += 1;
        e.view.pending_flags |= e.view.flag_bits.attacking();
    }

    fn direct_hit_dealt(&mut self) {
        if self.w.we(self.me).data.area_effect_on_hit.is_some() {
            self.w.area_effect_on_hit(self.me);
        }
    }

    fn owner_movement_on(&self) -> bool {
        self.w.as_ch(self.me).is_some() && character_entity::movement_on(self.w, self.me)
    }

    fn attack_recoil(&mut self, x: i32, y: i32) {
        if self.w.as_ch(self.me).is_some() {
            character_entity::recoil(self.w, self.me, x, y);
        }
    }

    fn next_hit_id(&mut self) -> i32 {
        self.w.next_hit_id()
    }

    fn deal_damage(&mut self, target: EntityRef, damage: i32, _hit_id: i32, direction_x: i32, direction_y: i32) {
        self.w.hits.deal_direct_hit(Some(self.me), target, damage, direction_x, direction_y);
    }

    fn launch_projectiles(&mut self, t: &mut TargetingState, target: Option<EntityRef>, sequence_index: i32, special: bool) {
        projectile_launcher::launch(self.w, self.me, t, target, sequence_index, special);
    }

    fn projectile_overridden(&self) -> bool {
        self.w.we(self.me).buffs.override_projectile().is_some()
    }

    fn entry_decides_projectile(&self) -> bool {
        self.w.we(self.me).data.attack_sequence.replaces_attack()
    }

    fn entry_fires(&self) -> bool {
        self.w.we(self.me).attack_projectile().is_some()
    }

    fn entry_action(&self) -> bool {
        self.w.we(self.me).attack_action().is_some()
    }

    fn run_entry_action(&mut self, target: Option<EntityRef>) {
        run_entry_action(self.w, self.me, target);
    }

    fn run_attack_action(&mut self, target: Option<EntityRef>) {
        run_attack_action(self.w, self.me, target);
    }

    fn run_additional_attack_action(&mut self, target: Option<EntityRef>, special: bool) {
        run_additional_attack_action(self.w, self.me, target, special);
    }

    fn run_attack_self_action(&mut self) {
        run_attack_self_action(self.w, self.me);
    }

    #[allow(clippy::too_many_arguments)]
    fn area_damage(
        &mut self,
        t: &TargetingState,
        x: i32,
        y: i32,
        radius: i32,
        damage: i32,
        tower_damage: i32,
        hit_id: i32,
    ) {
        damage_area(self.w, self.me, t, x, y, radius, damage, tower_damage, hit_id);
    }

    fn hit_listeners(&self) -> bool {
        !hit_listener_runs(self.w, self.me).is_empty()
            || berserking(self.w, self.me)
            || ghost_evo_running(self.w, self.me)
            || burst_attack_running(self.w, self.me)
            || snipe_running(self.w, self.me)
    }

    fn listened_damage(&mut self, damage: i32, hit_id: i32, crown_tower: bool) -> i32 {
        listened(self.w, self.me, damage, hit_id, crown_tower)
    }

    /// `actionHolder()` makes the holder first.
    fn attack_ended(&mut self) {
        action_holder::holder_mut(self.w, self.me);
        action_holder::attack_ended(self.w, self.me);
    }
}
