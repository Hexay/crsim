//! Build.resolvedObjects, writeResolverResult, ResolverParts/resolverParts and
//! setIndicatorOnTarget: the rows that ask a target resolver (the chains are in `chains.rs`).

use std::sync::Arc;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_row::GameRow;

use crate::battle::action::action_context::key;
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::Action;
use crate::battle::action::run_on_resolved_objects::{
    ConeShape, RunOnResolvedObjects, RunOnResolvedObjectsColumns,
};
use crate::battle::action::set_indicator_on_target::{
    SetIndicatorOnTarget, SetIndicatorOnTargetColumns,
};
use crate::battle::action::write_resolver_result_to_context::{
    WriteResolverResultToContext, WriteResolverResultToContextColumns,
};
use crate::battle::data::action_rows::build::Build;
use crate::battle::data::client_17_456;
use crate::battle::data::action_rows::fields::{bool, integer, integer_or, row_name, text};
use crate::battle::data::failure::{Built, Failure};
use crate::battle::filter::game_object_filter::GameObjectFilter;

const TARGET_RESOLVERS: &str = "target_resolvers";

/// `ResolverParts`: a resolver's filter, its shape as a cone (None for a Global one) and its
/// strategies.
pub(super) struct ResolverParts {
    pub(super) filter: Arc<GameObjectFilter>,
    pub(super) cone: Option<ConeShape>,
    pub(super) strategies: Vec<String>,
}

/// The resolver row a row names; an IllegalArgument failure for a name the table lacks.
fn resolver_row<'t>(build: &Build<'t>, resolver_name: &str) -> Built<&'t GameRow> {
    let resolvers = build.tables().table(TARGET_RESOLVERS)?;
    if !resolvers.has(resolver_name) {
        return Err(Failure::argument(format!(
            "no target resolver {resolver_name}"
        )));
    }
    Ok(resolvers.row(resolver_name)?)
}

/// A resolver's StrategyList, each element as text; empty when it is not a list.
fn strategies_of(resolver: &GameRow) -> Vec<String> {
    match resolver.value("StrategyList") {
        Some(list) if list.is_array() => list.elements().map(|v| v.as_text()).collect(),
        _ => Vec::new(),
    }
}

/// The filter a resolver names; refused when it names none.
fn filter_name(name: &str, resolver_name: &str, resolver: &GameRow) -> Built<String> {
    let filter = resolver.string("Filter")?;
    if filter.is_empty() {
        return Err(Failure::unsupported(format!(
            "{name} resolves through {resolver_name} with no filter, which is not modelled"
        )));
    }
    Ok(filter)
}

fn no_strategy(name: &str, resolver_name: &str) -> Failure {
    Failure::unsupported(format!(
        "{name} resolves through {resolver_name} with no strategy, which is not modelled"
    ))
}

impl Build<'_> {
    /// The ClassType of the shape row a resolver names; None for a name the shapes table lacks.
    fn shape_type(&self, shape: &str) -> Built<Option<String>> {
        let shapes = self.tables().table("shapes")?;
        Ok(if shapes.has(shape) {
            Some(shapes.row(shape)?.string("ClassType")?)
        } else {
            None
        })
    }

    fn shape_row(&self, shape: &str) -> Built<&GameRow> {
        Ok(self.tables().table("shapes")?.row(shape)?)
    }

    pub(in super::super) fn resolved_objects(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let resolver_name = text(f, "Resolver", "")?;
        if resolver_name.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} resolves with no target resolver, which is not modelled"
            )));
        }
        // 17.456 only (census parity): a Circle reads as resolver_parts reads it.
        if !client_17_456::plays(self.records().tables().version()) {
            let shape = resolver_row(self, &resolver_name)?.string("Shape")?;
            if self.shape_type(&shape)?.as_deref() == Some("Circle") {
                return Err(Failure::unsupported(format!(
                    "{name} resolves through {resolver_name}, whose shape {shape} is neither a Global nor a Cone one, which is not modelled"
                )));
            }
        }
        let parts = self.resolver_parts(name, &resolver_name)?;
        let columns = RunOnResolvedObjectsColumns {
            resolver: resolver_name,
            filter: parts.filter,
            cone: parts.cone,
            strategies: parts.strategies,
            amount: integer(f, "Amount")?,
            run_actions_on_self: bool(f, "RunActionsOnSelf")?,
            action: row_name(f.get("Action")),
            no_objects_action: row_name(f.get("ActionToRunOnSelfIfNoObjectsFound")),
        };
        Ok(Action::RunOnResolvedObjects(RunOnResolvedObjects::new(
            shared, columns,
        )))
    }

    pub(in super::super) fn write_resolver_result(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        let use_scratch = bool(f, "UseScratchBlackboard")?;
        let default_value = integer_or(f, "DefaultValue", -1)?;
        let result_key = key(&text(f, "ResultName", "")?);
        let resolver_name = text(f, "Resolver", "")?;
        let mut columns = WriteResolverResultToContextColumns {
            resolver: None,
            filter: None,
            cone: None,
            strategies: Vec::new(),
            use_scratch,
            default_value,
            key: result_key,
        };
        if !resolver_name.is_empty() {
            let parts = self.resolver_parts(name, &resolver_name)?;
            columns.resolver = Some(resolver_name);
            columns.filter = Some(parts.filter);
            columns.cone = parts.cone;
            columns.strategies = parts.strategies;
        }
        Ok(Action::WriteResolverResultToContext(
            WriteResolverResultToContext::new(shared, columns),
        ))
    }

    /// A resolver's parts as a row asks through it; a Circle shape is read as a cone that keeps
    /// every angle.
    pub(super) fn resolver_parts(&self, name: &str, resolver_name: &str) -> Built<ResolverParts> {
        let resolver = resolver_row(self, resolver_name)?;
        let shape = resolver.string("Shape")?;
        let shape_type = self.shape_type(&shape)?;
        let shape_type = shape_type.as_deref();
        let mut cone = None;
        if shape_type == Some("Cone") || shape_type == Some("Circle") {
            let row = self.shape_row(&shape)?;
            let circle = shape_type == Some("Circle");
            cone = Some(ConeShape {
                radius: row.int_value("Radius")?,
                angle: if circle { 360 } else { row.int_value("Angle")? },
                angle_offset: if circle {
                    0
                } else {
                    row.int_value("AngleOffset")?
                },
                use_direction: !circle && row.bool("UseGameObjectDirection")?,
                check_origin: row.bool("CheckOrigin")?,
            });
        } else if shape_type != Some("Global") {
            return Err(Failure::unsupported(format!(
                "{name} resolves through {resolver_name}, whose shape {shape} is not a Global, a Cone or a Circle one, which is not modelled"
            )));
        }
        let filter = filter_name(name, resolver_name, resolver)?;
        let strategies = strategies_of(resolver);
        if strategies.is_empty() {
            return Err(no_strategy(name, resolver_name));
        }
        Ok(ResolverParts {
            filter: self.records().filter(&filter)?,
            cone,
            strategies,
        })
    }

    pub(in super::super) fn set_indicator_on_target(
        &mut self,
        name: &str,
        shared: ActionRow,
        f: JNode<'_>,
    ) -> Built<Action> {
        self.refuse_shared(name, f, &["NextActionWait"])?;
        let resolver_name = text(f, "TargetResolver", "")?;
        if resolver_name.is_empty() {
            return Err(Failure::unsupported(format!(
                "{name} marks with no target resolver, which is not modelled"
            )));
        }
        let resolver = resolver_row(self, &resolver_name)?;
        let shape = resolver.string("Shape")?;
        if self.shape_type(&shape)?.as_deref() != Some("Global") {
            return Err(Failure::unsupported(format!(
                "{name} resolves through {resolver_name}, whose shape {shape} is not a Global one, which is not modelled"
            )));
        }
        let filter = filter_name(name, &resolver_name, resolver)?;
        let strategies = strategies_of(resolver);
        let columns = SetIndicatorOnTargetColumns {
            resolver: resolver_name,
            filter: self.records().filter(&filter)?,
            strategies,
            on_pick_new_target: self.action(f.get("OnPickNewTargetAction"))?,
            on_target_died: self.action(f.get("OnTargetDiedAction"))?,
            tags_without_target: self.rows.tag_mask(&text(
                f,
                "GameTagsToSetWhileHasNotTarget",
                "",
            )?)?,
            tags_with_target: self
                .rows
                .tag_mask(&text(f, "GameTagsToSetWhileHasTarget", "")?)?,
            pause_if_in_cooldown: bool(f, "PauseIfInCooldown")?,
            delay_before_search_ms: integer(f, "DelayBeforeSearchForNextTarget")?,
            pinned_active: self.expression(f.get("PinnedActiveExpression"))?,
            pinned_x: self.expression(f.get("PinnedPositionXExpression"))?,
            pinned_y: self.expression(f.get("PinnedPositionYExpression"))?,
        };
        Ok(Action::SetIndicatorOnTarget(SetIndicatorOnTarget::new(
            shared, columns,
        )))
    }
}
