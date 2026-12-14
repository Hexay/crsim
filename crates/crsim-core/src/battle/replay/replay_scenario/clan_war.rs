// Native-derived.
//! ReplayScenario's clan-war reading: a battle carrying `cw` (gmt 7) on a row that plays as
//! Ladder, its header and war fields. Its decks hold no tower selection (default_towers.rs).

use crsim_tables::JNode;

use super::constants::*;
use super::{ReplayScenario, required};
use crate::battle::replay::json_text::json_text;
use crate::battle::replay::scenario_error::Scenario;

pub const CLAN_WAR_FIELD: &str = "cw";
/// The fields beyond the Ladder ones a clan-war battle holds.
pub const CLAN_WAR_FIELDS: [&str; 4] = [CLAN_WAR_FIELD, "wmap", "cwl", "cwl2"];
/// The cw values walked: a war day and a preparation day, which play alike (both draw the
/// end rolls natively).
const CLAN_WAR_VALUES: [&str; 2] = [r#"{"prep":false}"#, r#"{"prep":true}"#];
const CLAN_WAR_GAME_MODE_TYPE: &str = "7";

impl ReplayScenario {
    pub(super) fn clan_war(battle: JNode<'_>) -> bool {
        battle.has(CLAN_WAR_FIELD)
    }

    pub(super) fn clan_war_fields(battle: JNode<'_>) -> &'static [&'static str] {
        if Self::clan_war(battle) { &CLAN_WAR_FIELDS } else { &[] }
    }

    /// The header of a clan-war battle over the row's Ladder one: gmt 7 and trail -1, the rest
    /// Ladder's (tps 1, te -1, lvlcap 0); cw pinned, the war's map and leagues carried.
    pub(super) fn clan_war_header(&mut self, battle: JNode<'_>, mode_header: Header) -> Scenario<Header> {
        if mode_header != ladder_header() || self.team_vs_team() {
            self.refuse(
                "a clan-war battle on a row that does not play as a Ladder 1v1, whose header is not established",
                format!("battle.gamemode={}", json_text(required(battle, "gamemode")?)),
            )?;
        }
        let cw = json_text(required(battle, CLAN_WAR_FIELD)?);
        if !CLAN_WAR_VALUES.contains(&cw.as_str()) {
            self.refuse(
                "a value of cw other than {\"prep\":false} or {\"prep\":true}, which has no production input",
                format!("cw={cw}"),
            )?;
        }
        self.put(
            "battle.cw",
            "consumed: marks a clan-war battle, whose header is gmt 7 and trail -1 and whose decks \
             may hold no tower selection; {\"prep\":false} or {\"prep\":true}, played alike",
        );
        self.put("battle.wmap", "carried: the war's map slot (table 111), one per game mode row; no battle input");
        self.put("battle.cwl", "carried: the clan war league (table 93); no battle input");
        self.put("battle.cwl2", "carried: the opposing clan's war league, equal to cwl; no battle input");
        let mut header = mode_header;
        header.insert("gmt".to_owned(), CLAN_WAR_GAME_MODE_TYPE.to_owned());
        header.insert("trail".to_owned(), "-1".to_owned());
        Ok(header)
    }
}
