// Native-derived.
//! A game mode's GlobalBuff: every character (troop, spawn or building) from its creation and every
//! tower from the deal carries it, forever; it folds with other buffs like any other (the maximum).

use super::BattleWorld;
use crate::battle::unit::buff_component;
use crate::battle::unit::buff_instance::FOREVER;
use crate::pathfinding::grid_entities::EntityRef;

impl BattleWorld {
    fn global_buff_name(&self) -> Option<String> {
        let mode = &self.ladder.as_ref()?.game_mode;
        let name = self.records().game_mode_global_buff(mode).ok()?;
        (!name.is_empty()).then_some(name)
    }

    /// Gives `entity` the match's GlobalBuff, when its game mode names one.
    pub fn apply_global_buff(&mut self, entity: EntityRef) {
        // F9 (crafted 16.635.8 Rage_Ladder): towers left out diverge 103647@221; × or + stacking 103444@241.
        let Some(name) = self.global_buff_name() else { return };
        let buff = self.buff_data(&name);
        let (level, side) = (self.we(entity).packed_level, self.we(entity).side());
        buff_component::apply(self, entity, buff, FOREVER, level, None, side);
    }

    /// The towers' GlobalBuff, given when the match is dealt (they stand before it).
    pub fn apply_global_buff_to_towers(&mut self) {
        let towers: Vec<EntityRef> =
            self.holder.entities().iter().copied().filter(|&e| self.as_tower(e).is_some()).collect();
        for tower in towers {
            self.apply_global_buff(tower);
        }
    }
}
