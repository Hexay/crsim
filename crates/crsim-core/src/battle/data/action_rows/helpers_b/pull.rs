//! Build.claimLocks, runOnContext and arcPull: the client 17.456 pull rows (action/pull.rs). Every
//! column no native shows another value of refuses by name.

use crsim_tables::JNode;

use crate::battle::action::action_context::key;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::functions::IntSupplier;
use crate::battle::action::pull::arc_pull::{ArcPull, ArcPullColumns};
use crate::battle::action::pull::claim_locks::{ClaimLocks, ClaimLocksColumns};
use crate::battle::action::pull::run_on_context::RunOnContext;
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::client_17_456;
use crate::battle::data::action_rows::fields::{bool, bool_or, integer, row_name, sets, text};
use crate::battle::data::failure::{Built, Failure};

fn unmodelled(name: &str, what: &str) -> Failure {
    Failure::unsupported(format!("{name} {what}, not modelled"))
}

impl Build<'_> {
    fn required_key(&self, name: &str, f: JNode<'_>, column: &str) -> Built<i32> {
        let named = text(f, column, "")?;
        if named.is_empty() {
            return Err(unmodelled(name, &format!("names no {column}")));
        }
        Ok(key(&named))
    }

    fn required_expression(&self, name: &str, f: JNode<'_>, column: &str) -> Built<IntSupplier> {
        self.expression(f.get(column))?
            .ok_or_else(|| unmodelled(name, &format!("has no {column}")))
    }

    pub(in super::super) fn claim_locks(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        let resolver = text(f, "Resolver", "")?;
        if resolver.is_empty() {
            return Err(unmodelled(name, "claims with no target resolver"));
        }
        let parts = self.resolver_parts(name, &resolver)?;
        let amount = integer(f, "Amount")?;
        if amount < 1 {
            return Err(unmodelled(name, &format!("claims {amount} objects")));
        }
        let columns = ClaimLocksColumns {
            resolver,
            filter: parts.filter,
            cone: parts.cone,
            strategies: parts.strategies,
            amount,
            lock_ms: self.required_expression(name, f, "LockDurationExpression")?,
            result_key: self.required_key(name, f, "ResultKey")?,
        };
        Ok(Action::ClaimLocks(ClaimLocks::new(shared, columns)))
    }

    pub(in super::super) fn run_on_context(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        self.refuse_unread(name, f, true, false, false)?;
        let list = self.required_key(name, f, "Key")?;
        let action = row_name(f.get("ActionToExecute")).ok_or_else(|| unmodelled(name, "names no ActionToExecute"))?;
        Ok(Action::RunOnContext(RunOnContext::new(shared, list, action)))
    }

    pub(in super::super) fn arc_pull(&mut self, name: &str, shared: ActionRow, f: JNode<'_>) -> Built<Action> {
        // libg 0x12cded0: with no TargetListKey the holder alone is pulled (slot 0 of 1, the centre).
        let lone = client_17_456::plays(self.records().tables().version()) && !sets(f, "TargetListKey");
        if lone {
            self.refuse_unread_but(name, f, false, false, true, false)?;
        } else {
            self.refuse_unread(name, f, true, false, false)?;
        }
        for (column, native) in [("DestinationMode", "Frozen"), ("LandingSpread", "Ring")] {
            let value = text(f, column, "")?;
            if value != native && !(lone && value.is_empty()) {
                return Err(unmodelled(name, &format!("pulls with {column} {value:?}")));
            }
        }
        if sets(f, "RequirePositionLock") && !(lone && !bool(f, "RequirePositionLock")?) {
            return Err(unmodelled(name, "sets RequirePositionLock"));
        }
        // libg drops only a queued pull when its instigator leaves; a running one goes on (vt+0xb8 no-op).
        if shared.abort_if_instigator_dies && !lone {
            return Err(unmodelled(name, "pulls while its instigator lives only"));
        }
        let columns = ArcPullColumns {
            x: self.required_expression(name, f, "XPositionExpression")?,
            y: self.required_expression(name, f, "YPositionExpression")?,
            time_ms: self.required_expression(name, f, "TimeExpression")?,
            spread_radius: match lone {
                true => IntSupplier::Const(0),
                false => self.required_expression(name, f, "SpreadRadiusExpression")?,
            },
            list_key: if lone { None } else { Some(self.required_key(name, f, "TargetListKey")?) },
            on_pull_start: row_name(f.get("OnPullStartAction")),
            on_landing: row_name(f.get("OnLandingAction")),
            // libg's loader (0x118f49c) defaults both to 1.
            avoid_water: bool_or(f, "AvoidWaterOnLanding", true)?,
            avoid_blocked: bool_or(f, "AvoidBlockedTilesOnLanding", true)?,
            peak_height: integer(f, "PeakHeight")?,
            peak_height_cap: integer(f, "PeakHeightCap")?,
        };
        Ok(Action::ArcPull(ArcPull::new(shared, columns)))
    }
}
