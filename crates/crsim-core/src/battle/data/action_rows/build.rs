//! ActionRows.Build: one tree being built, every row built so far and the rows still being built,
//! and the readers every class builder shares.
//! Split: build/readers.rs holds the column readers (interval rate, expressions, id lists, tag
//! masks, filters, `first`); this file holds the tree walk, the row checks and the action readers.

mod readers;

use std::collections::HashSet;

use crsim_tables::JNode;
use crsim_tables::battle::data::game_action::GameAction;
use crsim_tables::battle::data::game_row::shape;
use crsim_tables::battle::data::game_tables::GameTables;

pub(super) use readers::first;

use super::fields::{bool_or, integer, mistyped_what, row_name, sets, text, update_phase};
use super::{ActionRows, reads};
use crate::battle::action::action_row::ActionRow;
use crate::battle::action::battle_action::{Action, ActionId, ActionTree};
use crate::battle::data::action_binding::ActionBinding;
use crate::battle::data::battle_records::BattleRecords;
use crate::battle::data::cycle_reference::CycleReference;
use crate::battle::data::failure::{Built, Failure};

pub(crate) struct Build<'r> {
    pub(super) rows: &'r ActionRows,
    pub(super) binding: &'r dyn ActionBinding,
    tree: ActionTree,
    building: HashSet<String>,
}

impl<'r> Build<'r> {
    pub(super) fn new(rows: &'r ActionRows, binding: &'r dyn ActionBinding) -> Self {
        Build {
            rows,
            binding,
            tree: ActionTree::default(),
            building: HashSet::new(),
        }
    }

    pub(super) fn into_tree(self) -> ActionTree {
        self.tree
    }

    pub(super) fn tables(&self) -> &'r GameTables {
        &self.rows.tables
    }

    pub(super) fn records(&self) -> &'r BattleRecords {
        &self.rows.records
    }

    /// The tree so far, for a builder that looks at the class of an action it built.
    pub(super) fn get(&self, id: ActionId) -> &Action {
        self.tree.get(id)
    }

    /// Adds an action made from a built one (a `with_x` copy) without naming it built.
    pub(super) fn push(&mut self, action: Action) -> ActionId {
        self.tree.push(action)
    }

    /// `action(String)`: the action a row names, built; a field of another shape than its reader
    /// reads is refused, naming the row.
    pub(super) fn action_named(&mut self, name: &str) -> Built<ActionId> {
        match self.build_row(name) {
            Err(Failure::Mistyped(m)) => Err(Failure::unsupported(format!("{name} {m}"))),
            other => other,
        }
    }

    fn build_row(&mut self, name: &str) -> Built<ActionId> {
        if let Some(done) = self.tree.built(name) {
            return Ok(done);
        }
        if !self.building.insert(name.to_owned()) {
            // A row reached again through itself while it is built: the reference answers as the
            // row once it is built.
            return Ok(self.tree.push(Action::CycleReference(CycleReference::new(name))));
        }
        let row = self.tables().action(name)?;
        let f = row.fields();
        let kind = row.class_type.as_str();
        if reads::reads(kind).is_none() && !reads::INERT.contains(&kind) {
            return Err(Failure::unsupported(format!(
                "{name} is an {kind}, which the battle does not have"
            )));
        }
        self.check_columns(row)?;
        let shared = self.shared(row)?;
        let action = self.dispatch(name, kind, shared, f)?;
        self.building.remove(name);
        let id = self.tree.push(action);
        self.tree.mark_built(name, id);
        Ok(id)
    }

    /// Refuses a row that sets one of the given shared columns, which its class's run does not
    /// model.
    pub(super) fn refuse_shared(&self, name: &str, f: JNode<'_>, columns: &[&str]) -> Built<()> {
        for column in columns {
            let set = f.get(column).is_some_and(|value| {
                !value.is_null()
                    && if value.is_container_node() {
                        !value.is_empty()
                    } else if value.is_boolean() {
                        value.as_boolean()
                    } else {
                        !value.as_text().is_empty()
                    }
            });
            if set {
                return Err(Failure::unsupported(format!(
                    "{name} sets {column} on a {}, not modelled",
                    text(f, "ClassType", "")?
                )));
            }
        }
        Ok(())
    }

    /// Refuses a row that sets a column its class does not read, show or share.
    fn check_columns(&self, row: &GameAction) -> Built<()> {
        let kind = row.class_type.as_str();
        let class_reads = reads::reads(kind).unwrap_or(&[]);
        let inert = reads::INERT.contains(&kind);
        for column in row.fields().field_names() {
            if !reads::SHARED.contains(&column)
                && !reads::PRESENTATION.contains(&column)
                && !reads::RESOLVED.contains(&column)
                && !class_reads.contains(&column)
                && !inert
            {
                return Err(Failure::unsupported(format!(
                    "{} sets {column}, which is not modelled",
                    row.name
                )));
            }
        }
        if inert && row.fields().has("GameTagsToSet") {
            return Err(Failure::unsupported(format!(
                "{} is inert but sets tags, which is not modelled",
                row.name
            )));
        }
        Ok(())
    }

    /// The columns every row shares. A bare effect row's stop gate is not compiled.
    fn shared(&mut self, row: &GameAction) -> Built<ActionRow> {
        let f = row.fields();
        if self.next_chain_returns(&row.name)? {
            return Err(Failure::unsupported(format!(
                "{} chains NextAction back to itself, which the loader clears, not modelled",
                row.name
            )));
        }
        let bare_effect = row.class_type == "ActionPlayEffect"
            && !bool_or(f, "Singleton", false)?
            && text(f, "GameTagsToSet", "")?.is_empty();
        // Gotcha: order is observable: each column is read, and refused, in this order.
        let mut shared = ActionRow::builder(row.name.clone());
        shared.phase = update_phase(f)?;
        shared.delay_ms = integer(f, "ActionDelay")?;
        shared.singleton = bool_or(f, "Singleton", false)?;
        shared.next_action = self.action(f.get("NextAction"))?;
        shared.next_action_wait = bool_or(f, "NextActionWait", false)?;
        shared.tags = match f.get("GameTagsToSet") {
            Some(v) => self.rows.tag_mask(&v.as_text())?,
            None => 0,
        };
        shared.execute_if = self.expression(f.get("ExecuteIfTrue"))?;
        shared.force_stop_if = if bare_effect {
            None
        } else {
            self.expression(f.get("ForceStopIfTrue"))?
        };
        shared.paused_if = self.expression(f.get("ActionPausedIfTrue"))?;
        shared.abort_if_instigator_dies = bool_or(f, "AbortIfInstigatorDies", true)?;
        Ok(shared)
    }

    /// Whether the row's NextAction chain, followed by name, leads back to the row.
    fn next_chain_returns(&self, name: &str) -> Built<bool> {
        let mut seen = HashSet::new();
        let tables = self.tables();
        let mut next = row_name(tables.action(name)?.fields().get("NextAction"));
        while let Some(n) = next {
            if !seen.insert(n.clone()) {
                break;
            }
            if n == name {
                return Ok(true);
            }
            next = row_name(tables.action(&n)?.fields().get("NextAction"));
        }
        Ok(false)
    }

    /// `action(JsonNode)`: a named action, a row inline by name, or None for none.
    pub(super) fn action(&mut self, reference: Option<JNode<'_>>) -> Built<Option<ActionId>> {
        let Some(reference) = reference.filter(|r| !r.is_null()) else {
            return Ok(None);
        };
        let named = if reference.is_object() {
            reference.get("action")
        } else {
            Some(reference)
        };
        let Some(named) = named.filter(|n| n.is_textual()) else {
            return Err(mistyped_what(&format!(
                "names an action as {} where a row's name is read",
                shape(reference)
            )));
        };
        let name = named.as_text();
        if name.is_empty() {
            return Ok(None);
        }
        self.action_named(&name).map(Some)
    }

    /// `actions(JsonNode)`: the list holds None for an element naming no action.
    pub(super) fn actions(&mut self, references: Option<JNode<'_>>) -> Built<Vec<Option<ActionId>>> {
        let mut out = Vec::new();
        match references {
            Some(r) if r.is_array() => {
                for reference in r.elements() {
                    out.push(self.action(Some(reference))?);
                }
            }
            Some(r) if !r.is_null() => out.push(self.action(Some(r))?),
            _ => {}
        }
        Ok(out)
    }

    /// `refuseUnread(name, f, singleton, startGated, tagged)`: refuses a row that sets a shared
    /// column its class's run does not read.
    pub(super) fn refuse_unread(
        &self,
        name: &str,
        f: JNode<'_>,
        singleton: bool,
        start_gated: bool,
        tagged: bool,
    ) -> Built<()> {
        self.refuse_unread_but(name, f, singleton, start_gated, tagged, false)
    }

    /// `refuse_unread` that, with `next_unwaited`, lets a NextAction started with the action
    /// (NextActionWait false) through: the holder schedules it, whatever the class's run.
    pub(super) fn refuse_unread_but(
        &self,
        name: &str,
        f: JNode<'_>,
        singleton: bool,
        start_gated: bool,
        tagged: bool,
        next_unwaited: bool,
    ) -> Built<()> {
        let next_read = next_unwaited && !bool_or(f, "NextActionWait", false)?;
        let mut columns = if next_read { vec![] } else { vec!["NextAction"] };
        columns.extend([
            "ActionPausedIfTrue",
            "ForceStopIfTrue",
            "ActionDelay",
            "UpdatePhase",
        ]);
        if !tagged {
            columns.push("GameTagsToSet");
        }
        if !start_gated {
            columns.push("ExecuteIfTrue");
        }
        if singleton {
            columns.push("Singleton");
        }
        for column in columns {
            if sets(f, column) {
                return Err(Failure::unsupported(format!(
                    "{name}, an {}, sets {column}, which is not modelled",
                    text(f, "ClassType", "")?
                )));
            }
        }
        Ok(())
    }
}
