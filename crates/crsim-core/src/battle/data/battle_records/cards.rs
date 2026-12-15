//! The facade's card methods (see CardRecords).

use std::sync::Arc;

use super::BattleRecords;
use crate::battle::data::client_17_456;
use crate::battle::data::failure::Built;
use crate::battle::deploy::deploy_card::DeployCard;
use crate::battle::r#match::match_card::MatchCard;
use crate::battle::unit::unit_data::UnitData;

impl BattleRecords {
    pub fn card_group(&self, name: &str) -> Built<Vec<String>> {
        self.card_records.card_group(self, name)
    }

    pub fn card_group_heroes(&self, name: &str) -> Built<Vec<String>> {
        self.card_records.card_group_heroes(self, name)
    }

    /// A 17.456 card new in that client refuses (`client_17_456::check_card`).
    fn check_17_456(&self, name: &str) -> Built<()> {
        if self.client_17_456 {
            client_17_456::check_card(self.tables(), name)?;
        }
        Ok(())
    }

    pub fn card(&self, name: &str) -> Built<Arc<DeployCard>> {
        self.decoded.cards.get_or_decode(name, || {
            self.check_17_456(name)?;
            self.card_records.card(self, name)
        })
    }

    pub fn with_stagger_of_card(&self, card: &DeployCard, named: &str) -> Built<Arc<DeployCard>> {
        self.card_records.with_stagger_of_card(self, card, named).map(Arc::new)
    }

    pub fn card_champion(&self, name: &str) -> Built<Option<Arc<UnitData>>> {
        let champion = self.decoded.card_champions.get_or_decode(name, || {
            self.check_17_456(name)?;
            self.card_records.card_champion(self, name)
        })?;
        Ok((*champion).clone())
    }

    pub fn match_card(&self, name: &str) -> Built<Arc<MatchCard>> {
        self.decoded.match_cards.get_or_decode(name, || {
            self.check_17_456(name)?;
            self.card_records.match_card(self, name)
        })
    }

    pub fn troop_card(&self, name: &str) -> Built<bool> {
        self.card_records.troop_card(self, name)
    }

    pub fn spell_card(&self, name: &str) -> Built<bool> {
        self.card_records.spell_card(self, name)
    }

    pub fn spell_or_building_card(&self, name: &str) -> Built<bool> {
        self.card_records.spell_or_building_card(self, name)
    }
}
