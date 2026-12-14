//! Barrage, ghost, target indicator, taunt, clone and selector runs.

use crate::battle::unit::world_observer::EventValue;

use super::WorldEvents;
use super::values::*;

impl WorldEvents {
    pub fn barrage_started(&mut self, tick: i32, owner: i32, action: &str, phase: i32) {
        self.record("barrageStarted", tick, vec![r(owner), s(action), i(phase)]);
    }

    pub fn barrage_stepped(&mut self, tick: i32, owner: i32, action: &str, made: &[i32]) {
        self.record(
            "barrageStepped",
            tick,
            vec![r(owner), s(action), refs(made)],
        );
    }

    pub fn ghost_evo_started(&mut self, tick: i32, ghost: i32, action: &str, phase: i32) {
        self.record("ghostEvoStarted", tick, vec![r(ghost), s(action), i(phase)]);
    }

    pub fn ghost_summoned(
        &mut self,
        tick: i32,
        ghost: i32,
        reference: i32,
        x: i32,
        y: i32,
        countdown_ms: i32,
    ) {
        let args = vec![r(ghost), r(reference), i(x), i(y), i(countdown_ms)];
        self.record("ghostSummoned", tick, args);
    }

    pub fn target_indicator_logged(&mut self, tick: i32, unit: i32, event: EventValue) {
        self.record("targetIndicatorLogged", tick, vec![r(unit), event]);
    }

    pub fn taunt_performed(
        &mut self,
        tick: i32,
        unit: i32,
        action: &str,
        phase: i32,
        instigator: i32,
        forced: i32,
    ) {
        let args = vec![r(unit), s(action), i(phase), r(instigator), r(forced)];
        self.record("tauntPerformed", tick, args);
    }

    pub fn taunt_stepped(
        &mut self,
        tick: i32,
        unit: i32,
        forced: Option<i32>,
        duration_ms: i32,
        falloff_ms: i32,
        calls: &[String],
    ) {
        let args = vec![
            r(unit),
            or(forced),
            i(duration_ms),
            i(falloff_ms),
            strs(calls),
        ];
        self.record("tauntStepped", tick, args);
    }

    pub fn clone_refused(&mut self, tick: i32, original: i32, reason: &str, instigator: i32) {
        self.record(
            "cloneRefused",
            tick,
            vec![r(original), s(reason), r(instigator)],
        );
    }

    pub fn buff_copied(&mut self, tick: i32, original: i32, clone: i32, copy: EventValue) {
        self.record("buffCopied", tick, vec![r(original), r(clone), copy]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn clone_buff_gate_asked(
        &mut self,
        tick: i32,
        area_effect: i32,
        buff: &str,
        clone: i32,
        path: &str,
        query: i32,
        refused: bool,
    ) {
        let args = vec![
            r(area_effect),
            s(buff),
            r(clone),
            s(path),
            i(query),
            b(refused),
        ];
        self.record("cloneBuffGateAsked", tick, args);
    }

    pub fn clone_move_started(&mut self, tick: i32, unit: i32, target_x: i32, target_y: i32) {
        self.record(
            "cloneMoveStarted",
            tick,
            vec![r(unit), i(target_x), i(target_y)],
        );
    }

    pub fn clone_move_ended(&mut self, tick: i32, unit: i32, resumed: bool) {
        self.record("cloneMoveEnded", tick, vec![r(unit), b(resumed)]);
    }

    pub fn selector_started(
        &mut self,
        tick: i32,
        area_effect: i32,
        action: &str,
        phase: i32,
        due: &[i32],
    ) {
        self.record(
            "selectorStarted",
            tick,
            vec![r(area_effect), s(action), i(phase), ints(due)],
        );
    }

    pub fn selector_stepped(
        &mut self,
        tick: i32,
        area_effect: i32,
        action: &str,
        step: EventValue,
    ) {
        self.record(
            "selectorStepped",
            tick,
            vec![r(area_effect), s(action), step],
        );
    }
}
