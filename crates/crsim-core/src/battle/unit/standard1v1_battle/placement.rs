//! A play's placement, cast and units, the placement mask,
//! previews and the tunnel. runPlay and its checks are plays.rs's.

use std::sync::Arc;

use crsim_tables::Refusal;

use crate::battle::battle::Battle;
use crate::battle::deploy::card_placement::{self, CardPlacementResult, Unit as CardPlacementUnit};
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::deploy::initial_delay::InitialDelay;
use crate::battle::deploy::mask_entity::MaskEntity;
use crate::battle::deploy::placement_search;
use crate::battle::entity_holder;
use crate::battle::r#match::evolution_item::EvolutionItem;
use crate::battle::r#match::mirror_item::MirrorItem;
use crate::battle::r#match::variant_item::VariantItem;
use crate::battle::unit::character_entity;
use crate::battle::unit::world_entity::thrown;
use crate::pathfinding::grid_entities::EntityRef;

use super::super::battle_world::BattleWorld;
use super::commands::{LANE_BASED_DEPLOY_SEQUENCE, Pay, Play, PlayBook, SYMMETRICAL_DEPLOY_SNAP};
use super::Standard1v1Battle;

impl Standard1v1Battle {
    pub fn placement_entities(&self, kept: impl Fn(&BattleWorld, EntityRef) -> bool) -> Vec<MaskEntity> {
        mask_entities_kept(&self.world, kept)
    }

    pub fn preview_placement(&self, card: &DeployCard, side: i32, x: i32, y: i32) -> CardPlacementResult {
        card_placement::place(
            self.world.tile_map,
            card,
            x,
            y,
            side,
            &mask_entities(&self.world),
            SYMMETRICAL_DEPLOY_SNAP,
            LANE_BASED_DEPLOY_SEQUENCE,
        )
    }

    pub fn search_placement(&self, card: &DeployCard, side: i32, x: i32, y: i32) -> Option<Vec<i32>> {
        let entities = mask_entities(&self.world);
        card_placement::search(self.world.tile_map, card, x, y, side, &entities, SYMMETRICAL_DEPLOY_SNAP)
    }
}

impl PlayBook {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn place<C>(
        &mut self,
        world: &mut BattleWorld,
        target: &Battle<C>,
        card: &Arc<DeployCard>,
        level: i32,
        side: i32,
        x: i32,
        y: i32,
        name: &str,
        pay: Option<Pay>,
        mirror: Option<MirrorItem>,
        variant: Option<VariantItem>,
        evolution: Option<EvolutionItem>,
    ) {
        let entities = mask_entities(world);
        let result = card_placement::place(
            world.tile_map,
            card,
            x,
            y,
            side,
            &entities,
            SYMMETRICAL_DEPLOY_SNAP,
            LANE_BASED_DEPLOY_SEQUENCE,
        );
        let deploy_index = world.ladder.as_ref().map_or(-1, |m| m.side(side).deploy_counter);
        let cast_id = if world.ladder.is_some() {
            deploy_index
        } else {
            let own = self.next_own_cast_id;
            self.next_own_cast_id -= 1;
            own
        };
        if let Some(pay) = &pay
            && result.placed()
        {
            let ladder = world.ladder.as_mut().expect("a paid play is a match's");
            match pay {
                Pay::Item(item) => ladder.play_item(side, item),
                Pay::Mirror(item) => ladder.play_mirror(side, item),
                Pay::Variant(item) => ladder.play_variant(side, item),
            }
        }
        if let Some(evolution) = &evolution
            && !result.placed()
        {
            world.ladder.as_mut().expect("a match").placement_refused(side, evolution);
        }
        if card.casts() && result.placed() {
            world.cast_spell(card, level - 1, side, result.x, result.y, name, deploy_index, cast_id);
        }
        let mut units = Vec::new();
        let mut previous: Option<EntityRef> = None;
        for unit in &result.units {
            // 17.456: libg's play (0x12c7228) makes the unit (0x1003b44, no buff) and applies the starting buff once, in its level setter 0x12a46c8.
            if unit.unit.starting_buff.is_some()
                && !crate::battle::data::client_17_456::plays(world.records().tables().version())
            {
                std::panic::panic_any(Refusal::new(format!(
                    "{} is played with a StartingBuff, which the play applies again, not modelled",
                    unit.unit.name
                )));
            }
            if unit.tunnels() {
                if card.group {
                    std::panic::panic_any(Refusal::new(format!(
                        "{} is a group whose unit tunnels, which no card is, not modelled",
                        card.name
                    )));
                }
                let tunnelled = self.tunnel(world, target, unit, level, side, result.x, result.y, name, deploy_index);
                world.ch_mut(tunnelled).entity.cast_id = cast_id;
                units.push(tunnelled);
                continue;
            }
            let start = unit.start.as_ref().expect("a unit that does not tunnel starts");
            let waits = start.state == InitialDelay::WAITING;
            let character = character_entity::construct_placed(
                world,
                unit.unit.clone(),
                format!("{name}_{}", unit.index),
                side,
                unit.x,
                unit.y,
                level,
                unit.lane,
                if waits { start.wait_ms } else { -1 },
            );
            world.ch_mut(character).deploy_index = deploy_index;
            world.ch_mut(character).entity.cast_id = cast_id;
            // libg 0x100d158 sets deploying (or waiting) only for a DeployTime above 0 (Heal_crazy_3, native OBH3).
            let stands = start.state < 0;
            if stands {
                world.ch_mut(character).entity.view.state = crate::pathfinding::grid_entity_state::STANDING;
            }
            if card.group {
                character_entity::link_after(world, character, previous);
                previous = Some(character);
            }
            if !waits && !stands {
                character_entity::entered_deploying(world, character);
                character_entity::deploy_gate(world, character);
            }
            // libg 0x100d158 adds with startComps=1: 0x12af618 runs the enabled components at play, which a deploy state turns off.
            if stands && crate::battle::data::client_17_456::plays(world.records().tables().version()) {
                entity_holder::add_registered(world, character);
            } else {
                entity_holder::add(world, character);
            }
            let tick = world.tick();
            let id = world.slot(character).base().id();
            crate::trace!(world, "Deploy_cardUnits", id, unit.unit.name.as_str(), unit.x, unit.y, start.state);
            world.events.character_played(tick, id);
            character_entity::start(world, character);
            units.push(character);
        }
        if !card.spell() && card.area_effect.is_some() && result.placed() {
            world.cast_spell(card, level - 1, side, result.x, result.y, name, deploy_index, cast_id);
        }
        if result.placed() {
            let deck_name = |index: i32| {
                world.ladder.as_ref().expect("a match").side(side).deck()[index as usize].name.clone()
            };
            let played = if let Some(mirror) = &mirror {
                deck_name(mirror.index)
            } else if let Some(variant) = &variant {
                deck_name(variant.index)
            } else if let Some(evolution) = &evolution {
                deck_name(evolution.index)
            } else {
                card.name.clone()
            };
            world.card_played(side, &card.name, &played, variant.is_some());
        }
        if world.ladder.is_some() && result.placed() {
            let champion = thrown(world.records().card_champion(&card.name));
            world.champion_card_played(side, champion.as_ref(), deploy_index, name);
        }
        self.plays.push(Arc::new(Play {
            name: name.to_owned(),
            side,
            x,
            y,
            tick: target.tick(),
            result: Some(result),
            units,
            match_code: 0,
            mirror,
            variant,
            evolution,
        }));
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn tunnel<C>(
        &mut self,
        world: &mut BattleWorld,
        _target: &Battle<C>,
        unit: &CardPlacementUnit,
        level: i32,
        side: i32,
        point_x: i32,
        point_y: i32,
        name: &str,
        deploy_index: i32,
    ) -> EntityRef {
        let character = character_entity::construct_placed(
            world,
            unit.unit.clone(),
            format!("{name}_{}", unit.index),
            side,
            unit.x,
            unit.y,
            level,
            unit.lane,
            -1,
        );
        world.ch_mut(character).deploy_index = deploy_index;
        let mut king = None;
        for &entity in world.holder.entities() {
            if let Some(tower) = world.as_tower(entity)
                && tower.data().king
                && tower.side() == side
            {
                king = Some(entity);
            }
        }
        // Native-derived (TvT tunnels).
        let origin = world.cast_site(side, king.expect("the side's king tower"));
        let king = world.we(origin);
        let (king_x, king_y) = (king.view.x, king.view.y);
        character_entity::tunnel_from(world, character, king_x, king_y, point_x, point_y);
        entity_holder::add_registered(world, character);
        let tick = world.tick();
        let id = world.slot(character).base().id();
        world.events.character_played(tick, id);
        character_entity::start(world, character);
        character
    }
}

pub(super) fn mask_entities(world: &BattleWorld) -> Vec<MaskEntity> {
    mask_entities_kept(world, |_, _| true)
}

pub(super) fn mask_entities_kept(
    world: &BattleWorld,
    kept: impl Fn(&BattleWorld, EntityRef) -> bool,
) -> Vec<MaskEntity> {
    let mut entities = Vec::new();
    let all = world.holder.entities().iter().chain(world.holder.queued());
    for &entity in all {
        if let Some(w) = world.as_we(entity)
            && kept(world, entity)
        {
            entities.push(placement_search::mask_entity(&w.data, w.side(), w.view.x, w.view.y, w.view.alive));
        }
    }
    entities
}
