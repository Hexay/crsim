//! Build.rampingBeam: client 17.456's ActionRampingBeamAttack (libg loader 0x11b1490).

use crsim_tables::JNode;

use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::ramping_beam::{RampingBeamAttack, RampingBeamColumns};
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::action_rows::fields::{bool_or, integer, integer_or, ints, sets, text};
use crate::battle::data::failure::{Built, Failure};

impl Build<'_> {
    pub(in super::super) fn ramping_beam(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let refused = |what: &str| Err(Failure::unsupported(format!("{name} is a ramping beam that {what}, which is not modelled")));
        if integer_or(f, "MinimumRange", 0)? != 0 {
            return refused("sets MinimumRange");
        }
        if sets(f, "NextAction") || sets(f, "GameTagsToSet") {
            return refused("sets NextAction or GameTagsToSet");
        }
        if text(f, "TargetFilter", "")?.is_empty() {
            return refused("has no TargetFilter");
        }
        let stage_durations_ms = ints(f, "StageDurations")?;
        let mut damage_stages = Vec::new();
        if let Some(stages) = f.get("DamageStages").filter(|s| s.is_array()) {
            for stage in stages.elements() {
                damage_stages.push(self.taken_damage(name, Some(stage))?);
            }
        }
        let max_beams = integer_or(f, "MaxBeams", 1)?;
        let hit_speed_ms = integer(f, "HitSpeed")?;
        // libg 0x11b1100 rejects these shapes outright.
        if max_beams < 1
            || hit_speed_ms < 1
            || damage_stages.len() != stage_durations_ms.len() + 1
            || stage_durations_ms.iter().any(|&d| d < 1)
        {
            return refused("has an invalid capacity, timing or stage arrays");
        }
        let columns = RampingBeamColumns {
            max_beams,
            range: integer_or(f, "Range", 0)?,
            load_time_ms: integer_or(f, "LoadTime", 0)?,
            hit_speed_ms,
            stage_durations_ms,
            damage_stages,
            target_filter: self.records().filter(&f.path("TargetFilter").as_text())?,
            reset_on_shield_lost: bool_or(f, "ResetOnShieldLost", true)?,
        };
        Ok(Action::RampingBeamAttack(RampingBeamAttack::new(shared, columns)))
    }
}
