//! Card plays, tethers, segment queries and the champion slots' elixir.
//! The king elixir source is the match (`self.ladder`), which reads `sides`.

use std::sync::Arc;

use super::BattleWorld;
use crate::battle::action::action_holder::{self, OWN_DELAY};
use crate::battle::action::action_instance::{put_run, take_run};
use crate::battle::action::action_owner::name_of;
use crate::battle::action::action_run::Run;
use crate::battle::action::battle_action::Action;
use crate::battle::data::client_17_456;
use crate::battle::filter::game_object_filter::GameObjectFilter;
use crate::battle::r#match::ladder_match::LadderMatch;
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::spawn::spawn_host;
use crate::battle::unit::area_effect_entity;
use crate::battle::unit::champion_controller::{self, ChampionController};
use crate::battle::unit::champion_view::ChampionView;
use crate::battle::unit::entity_filter_subject::EntityFilterSubject;
use crate::battle::unit::king_elixir::SCALE;
use crate::battle::unit::tower_entity;
use crate::battle::unit::unit_data::UnitData;
use crate::battle::unit::world_entity::{self, thrown};
use crate::battle::unit::world_events::values;
use crate::pathfinding::grid_entities::EntityRef;
use crate::pathfinding::index::segment_tests;

impl BattleWorld {
    /// Gotcha: the listeners are a copy of the running list; an instance removed meanwhile is skipped.
    pub fn card_played(&mut self, side: i32, deployed: &str, played: &str, variant: bool) {
        let mut all = self.holder.entities().to_vec();
        all.extend_from_slice(self.holder.queued());
        let areas_hear = self.records.as_ref().is_some_and(|r| client_17_456::plays(r.tables().version()));
        for owner in all {
            // 17.456 (craft SVA t4138): an area effect's listener hears too (Skeleton_chaos_1_aeo_controller).
            let holder = match self.as_aoe(owner) {
                Some(a) if areas_hear => Some(&a.action_holder),
                _ => self.as_we(owner).and_then(|e| e.action_holder.as_ref()),
            };
            let Some(holder) = holder else {
                continue;
            };
            let serials: Vec<u32> = holder.running.iter().map(|i| i.serial).collect();
            for serial in serials {
                let Some(instance) = action_holder::holder(self, owner).and_then(|h| h.instance(serial)) else {
                    continue;
                };
                let (listener, enemy_plays) =
                    (matches!(instance.run, Run::CardDeployListenerRun(_)), matches!(instance.run, Run::RunOnCardDeployRun));
                if listener {
                    self.listener_heard(owner, serial, side, deployed, played, variant);
                } else if enemy_plays {
                    self.enemy_play_heard(owner, serial, side, deployed, played);
                }
            }
        }
    }

    fn listener_heard(&mut self, owner: EntityRef, serial: u32, side: i32, deployed: &str, played: &str, variant: bool) {
        let action = action_holder::holder(self, owner).and_then(|h| h.instance(serial)).expect("a listed run").action;
        let tree = self.tree(action.tree);
        let Action::CardDeployListener(row) = tree.get(tree.resolve(action.id)) else {
            unreachable!("a CardDeployListener.Run runs a CardDeployListener");
        };
        let action_name = name_of(self, action);
        let (owner_side, owner_name) = match self.as_aoe(owner) {
            Some(a) => (a.side, a.name.clone().unwrap_or_default()),
            None => (self.we(owner).side(), self.we(owner).name().to_owned()),
        };
        let records = self.records.clone().expect("a world with records");
        let mut deployed_cost = || {
            if variant {
                crate::refuse!(
                    "{played} played as {deployed} is counted by {owner_name}'s {action_name}, which \
                     listens for its side's card plays: the elixir a variant card's play adds to \
                     the count is not modelled"
                );
            }
            thrown(records.match_card(deployed)).cost
        };
        let hero_form = |card: &str| thrown(records.match_card(card)).form == MatchCard::HERO_FORM;
        let Some(mut run) = take_run(self, owner, serial) else { return };
        let Run::CardDeployListenerRun(r) = &mut run else { unreachable!() };
        let scheduled = r.hear(row, owner_side, side, deployed, played, &mut deployed_cost, &hero_form);
        let total = r.total;
        put_run(self, owner, serial, run);
        self.schedule_heard(owner, scheduled.as_deref());
        let id = self.base_id(owner);
        self.events.card_play_heard(self.tick, id, &action_name, side, played, deployed, total, scheduled.as_deref());
    }

    fn enemy_play_heard(&mut self, owner: EntityRef, serial: u32, side: i32, deployed: &str, played: &str) {
        let action = action_holder::holder(self, owner).and_then(|h| h.instance(serial)).expect("a listed run").action;
        let tree = self.tree(action.tree);
        let Action::RunOnCardDeploy(row) = tree.get(tree.resolve(action.id)) else {
            unreachable!("a RunOnCardDeploy run runs a RunOnCardDeploy");
        };
        let owner_side = self.as_aoe(owner).map_or_else(|| self.we(owner).side(), |a| a.side);
        let scheduled = row.hear(owner_side, side).map(str::to_owned);
        self.schedule_heard(owner, scheduled.as_deref());
        let (id, action_name) = (self.base_id(owner), name_of(self, action));
        self.events.card_play_heard(self.tick, id, &action_name, side, played, deployed, 0, scheduled.as_deref());
    }

    fn schedule_heard(&mut self, owner: EntityRef, scheduled: Option<&str>) {
        if let Some(scheduled) = scheduled {
            let (built, holder) = if self.as_aoe(owner).is_some() {
                (area_effect_entity::build_action(self, owner, scheduled), owner)
            } else {
                (world_entity::build_action(self, owner, scheduled), world_entity::action_holder(self, owner))
            };
            action_holder::schedule_caused(self, holder, built, OWN_DELAY, false, Some(holder));
        }
    }

    pub fn goblinstein_death_area(&mut self, owner: EntityRef, row: &str, x: i32, y: i32) -> EntityRef {
        let (side, level) = (self.aoe(owner).side, self.aoe(owner).packed_level);
        let source = spawn_host::name(self, owner);
        let death_area = self.create_area_effect_parented(
            row,
            x,
            y,
            side,
            level,
            None,
            "goblinstein_death",
            &source,
            Some(owner),
            None,
        );
        if self.aoe(owner).clone {
            self.aoe_mut(death_area).mark_clone();
        }
        death_area
    }

    pub fn tether_activation(&mut self, owner: EntityRef, target: EntityRef, row: Option<&str>) {
        let Some(row) = row else {
            return;
        };
        let rows = self.actions.clone().expect("a world with action rows");
        let (built, holder) = if self.as_aoe(target).is_some() {
            (thrown(rows.build(row, &area_effect_entity::binding(self, target))), target)
        } else {
            let built = thrown(rows.build(row, &self.binding(target)));
            (built, world_entity::action_holder(self, target))
        };
        let action = self.adopt(built);
        action_holder::schedule_caused(self, holder, action, OWN_DELAY, false, Some(owner));
        let (o, t) = (self.base_id(owner), self.base_id(target));
        self.events.tether_activated(self.tick, o, t, row);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn segment_query(
        &mut self,
        owner: EntityRef,
        ax: i32,
        ay: i32,
        bx: i32,
        by: i32,
        width: i32,
        filter: Option<&GameObjectFilter>,
    ) -> Option<Vec<EntityRef>> {
        let a = self.aoe(owner);
        let (team, name) = (a.side & 1, a.data.name.clone());
        self.segment_query_nullable(team, &name, ax, ay, bx, by, width, filter)
    }

    /// With its nulls: None with no
    /// filter or no free result list.
    #[allow(clippy::too_many_arguments)]
    pub fn segment_query_nullable(
        &mut self,
        team: i32,
        name: &str,
        ax: i32,
        ay: i32,
        bx: i32,
        by: i32,
        width: i32,
        filter: Option<&GameObjectFilter>,
    ) -> Option<Vec<EntityRef>> {
        let filter = filter?;
        let w: &BattleWorld = self;
        // entityOf(view) is the view's own ref.
        let found = w.index.segment_query(ax, ay, bx, by, width, |view| {
            filter
                .matches(&EntityFilterSubject::new(w, world_entity::filter_subject(w, view)), team, name)
                .unwrap_or_else(|r| std::panic::panic_any(r))
                && segment_tests::within_segment(w, view, ax, ay, bx, by, width)
        })?;
        self.index.release(Some(&found[..]));
        Some(found)
    }

    /// Gotcha: this answers a Vec, so "no free result list" is empty here; a caller
    /// that tells them apart uses `segment_query_nullable`.
    #[allow(clippy::too_many_arguments)]
    pub fn segment_query_team(
        &mut self,
        team: i32,
        name: &str,
        ax: i32,
        ay: i32,
        bx: i32,
        by: i32,
        width: i32,
        filter: &GameObjectFilter,
    ) -> Vec<EntityRef> {
        self.segment_query_nullable(team, name, ax, ay, bx, by, width, Some(filter)).unwrap_or_default()
    }

    pub fn tether_hit_action(&mut self, owner: EntityRef, target: EntityRef, row: &str) {
        let built = world_entity::build_action(self, target, row);
        let holder = world_entity::action_holder(self, target);
        action_holder::schedule_caused(self, holder, built, OWN_DELAY, false, Some(owner));
        let (o, t) = (self.base_id(owner), self.base_id(target));
        self.events.tether_hit_action(self.tick, o, t, row);
    }

    // Native-derived: TvT champions.
    /// Every seat's king hears the play (each controller keeps only its own side's): under 2v2, four.
    pub fn champion_card_played(&mut self, side: i32, champion: Option<&Arc<UnitData>>, index: i32, play: &str) {
        for king_side in 0..if self.team_vs_team() { 4 } else { 2 } {
            if let Some(king) = self.king_tower(king_side) {
                tower_entity::champion_card_played(self, king, side, champion, index, play);
            }
        }
    }

    fn king_elixir(&mut self) -> &mut LadderMatch {
        self.ladder.as_mut().expect("a match's king elixir")
    }

    pub fn whole_elixir(&mut self, side: i32) -> i32 {
        self.king_elixir().side(side).whole_elixir()
    }

    pub fn king_elixir_spend(&mut self, side: i32, amount: i32) {
        self.king_elixir().side_mut(side).spend(amount);
    }

    /// LadderMatch's KingElixir.add :396.
    fn king_elixir_add(&mut self, side: i32, amount: i32) {
        let ladder = self.king_elixir();
        let max_mana = ladder.max_mana();
        ladder.side_mut(side).add(amount, max_mana);
    }

    pub fn champion_refund(&mut self, slot: &ChampionController, mana: i32) {
        let side = champion_controller::side(self, slot);
        let before = self.elixir(side);
        self.king_elixir_add(side, mana * SCALE);
        let rendered = values::champion_controller(self, slot);
        let after = self.elixir(side);
        self.events.champion_refunded(self.tick, rendered, mana, before, after);
    }

    pub fn undelivered_cost_returned(&mut self, unit: EntityRef, mana: i32) {
        let side = self.we(unit).side();
        let before = self.elixir(side);
        self.king_elixir_add(side, mana * SCALE);
        let (id, after) = (self.base_id(unit), self.elixir(side));
        self.events.undelivered_cost_returned(self.tick, id, mana, before, after);
    }

    pub fn champion_views(&mut self, side: i32) -> Vec<ChampionView> {
        if !self.champion_views_wanted {
            return Vec::new();
        }
        let mask = self.flag_bits.ability_disabled() | self.flag_bits.ability_cooldown_paused();
        let mut views = Vec::new();
        for &entity in self.holder.entities() {
            if let Some(unit) = self.as_ch(entity)
                && unit.entity.side() == side
                && unit.entity.data.champion
            {
                views.push(ChampionView {
                    name: unit.entity.name().to_owned(),
                    row: unit.entity.data.name.clone(),
                    deploy_index: unit.deploy_index,
                    state: unit.entity.view.state,
                    pending: unit.ability_pending(),
                    warning: unit.ability_warning_countdown(),
                    tags: unit.entity.view.flags & mask,
                    cloned: unit.clone,
                });
            }
        }
        views
    }

    pub fn elixir(&mut self, side: i32) -> i32 {
        self.king_elixir().side(side).elixir
    }
}
