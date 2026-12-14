// Native-derived (Competitive_Multideck, Tournament).
//! A battle's own level cap. libg's FUN_00df4408 reads the battle's lvlcap for every card level adjustment
//! outside Level1..Level15 (CLA 3..17, whose cap is CLA - 2): here CompetitiveLeagues (CLA 18) and a gmt 2
//! battle under Tournament. The replay's card and tower levels are already capped; the king's kt is not, and
//! libg caps it (FUN_00e18638 → FUN_00df4a04).

use crsim_tables::JNode;

use super::constants::{Header, TOURNAMENT_GMT, TOURNAMENT_ID_CARRIED, TOURNAMENT_ID_FIELDS};
use super::{ReplayScenario, required};
use crate::battle::data::client_17_456;
use crate::battle::replay::json_text::json_text;
use crate::battle::replay::replay_format;
use crate::battle::replay::scenario_error::Scenario;

pub const COMPETITIVE_LEAGUES: &str = "CompetitiveLeagues";
/// The tps of a CompetitiveLeagues battle under its event (natives 193635 and the cap captures).
const COMPETITIVE_TPS: &str = "3";
/// The highest king and card level (the location's +0x36c in libg; 16.635's top level).
const TOP_LEVEL: i32 = 16;

impl ReplayScenario {
    /// The event header of a CompetitiveLeagues battle: tps 3 and its lvlcap carried as the level cap.
    pub(super) fn competitive_leagues_header(&mut self, battle: JNode<'_>, header: &mut Header) -> Scenario<()> {
        self.carry_level_cap(battle, header, "a CompetitiveLeagues level cap", "the league's level cap", false)?;
        header.insert("tps".to_owned(), COMPETITIVE_TPS.to_owned());
        Ok(())
    }

    /// The header of a player-made tournament's battle (gmt 2) under any Tournament-adjusted row the mode gate
    /// admits: gmt 2, trail -1, its lvlcap carried as the level cap and its tournament id carried (natives 062315
    /// Tournament, OT crafts Overtime_Tournament).
    pub(super) fn tournament_header(&mut self, battle: JNode<'_>) -> Scenario<Header> {
        let mut header = Header::new();
        header.insert("gmt".to_owned(), TOURNAMENT_GMT.to_owned());
        header.insert("trail".to_owned(), "-1".to_owned());
        self.carry_level_cap(battle, &mut header, "a Tournament level cap", "the tournament's level cap", true)?;
        // lvlcap 0: the king capped at the Friendly level (walk: only 11 brings both lvlcap-0 replays into band).
        if self.level_cap[0] == 0 {
            self.level_cap[0] = self.friendly_level()?;
        }
        for field in TOURNAMENT_ID_FIELDS.iter().filter(|f| battle.has(f)) {
            self.put(format!("battle.{field}"), TOURNAMENT_ID_CARRIED);
        }
        Ok(header)
    }

    /// `kind` names the cap in a refusal, `what` in the field's consumed note; `zero` admits lvlcap 0.
    fn carry_level_cap(
        &mut self,
        battle: JNode<'_>,
        header: &mut Header,
        kind: &str,
        what: &str,
        zero: bool,
    ) -> Scenario<()> {
        let cap = required(battle, "lvlcap")?;
        let input = format!("battle.lvlcap={}", json_text(cap));
        let lowest = if zero { 0 } else { 1 };
        if !cap.is_int() || !(lowest..=TOP_LEVEL).contains(&cap.as_int()) {
            self.refuse(format!("{kind} that is not a level"), input.clone())?;
        }
        let minimum = battle.path(replay_format::CARD_LEVEL_MIN_FIELD);
        self.level_cap = [cap.as_int(), if minimum.is_int() { minimum.as_int() } else { 0 }];
        self.put(
            "battle.lvlcap",
            format!("consumed: {what}, the king's level at most it (replay card and tower levels are capped)"),
        );
        header.insert("lvlcap".to_owned(), cap.as_int().to_string());
        Ok(())
    }

    /// Client 17.456: a Friendly gmt 2 battle's lvlcap at the Friendly level, which every card, king and tower
    /// already plays at, so it is inert (natives 20261202-202955, -203054 run byte-exact with it read as 0).
    pub(super) fn friendly_tournament_cap(&self, battle: JNode<'_>, header: &mut Header) {
        let cap = battle.path("lvlcap");
        if client_17_456::plays(self.tables.version())
            && battle.path("gmt").as_text() == TOURNAMENT_GMT
            && cap.is_int()
            && cap.as_int() == self.friendly_level
        {
            header.insert("lvlcap".to_owned(), cap.as_int().to_string());
        }
    }

    /// The king's level from its kt (FUN_00df4a04): raised to the card level minimum when that is a level no
    /// higher than the cap (or there is no cap), then at most the cap.
    pub(super) fn capped_king(&self, kt: i32) -> i32 {
        let [cap, minimum] = self.level_cap;
        let raised = if minimum >= 1 && (minimum <= cap || cap == 0) { kt.max(minimum) } else { kt };
        if cap > 0 { raised.min(cap) } else { raised }
    }
}
