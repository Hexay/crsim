//! Linking EXT rows to their bases.

use indexmap::IndexMap;

use super::{Link, Resolver};
use crate::model::{RowKey, Source};
use crate::schema::is_digits;
use crate::value::Value;

/// Per table, the pending EXT rows by name, to the name of the base each waits for.
type Pending = IndexMap<String, IndexMap<String, String>>;

fn before(s: &str, c: char) -> &str {
    s.split_once(c).map_or(s, |(a, _)| a)
}

fn after(s: &str, c: char) -> &str {
    s.split_once(c).map_or("", |(_, b)| b)
}

impl Resolver<'_> {
    fn find_base(&self, token: &str, name: &str) -> Option<RowKey> {
        let table = self.schema.token(token).unwrap_or_else(|| "null".into());
        let key = (table.clone(), name.to_owned());
        if self.rows.contains_key(&key) {
            return Some(key);
        }
        let i = self.combined.iter().position(|t| *t == table)?;
        let other = (
            self.combined[if i == 0 { 1 } else { 0 }].clone(),
            name.to_owned(),
        );
        self.rows.contains_key(&other).then_some(other)
    }

    fn base_of(&self, layer: usize) -> String {
        self.layers[layer]
            .values
            .get("Base")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    }

    /// The at-creation rule: linked when made if its base exists, else when its base is made.
    pub(super) fn link_ext(&mut self, key: &RowKey, seen: &mut Vec<RowKey>) {
        let row = &self.rows[key];
        if row.link != Link::None || row.origin != Source::Ext || seen.contains(key) {
            return;
        }
        let ext = row.own[0];
        let base = self.base_of(ext);
        let Some(target) = self.find_base(before(&base, '.'), after(&base, '.')) else {
            self.rows[key].link = Link::Dropped;
            return;
        };
        seen.push(key.clone());
        self.link_ext(&target, seen);
        seen.pop();
        let created = self.rows[&target]
            .own
            .first()
            .map_or(0.0, |l| self.layers[*l].seq);
        let at = if created < self.layers[ext].seq {
            self.layers[ext].seq
        } else {
            created
        };
        let inherited = self.stack(&target, Some(at));
        let own = self.rows[key].own.clone();
        for l in own {
            self.resolve_operators(l, &inherited);
        }
        let row = &mut self.rows[key];
        row.link = Link::At(at);
        row.inherited = inherited;
    }

    /// The deferred rule, replayed over the layers in load order: an EXT section makes its row
    /// pending; any other section adds its layer and links the pending rows whose base it is, and
    /// theirs in turn; after the load, each table's pending rows link to their bases' final layers
    /// until a pass links none.
    pub(super) fn link_deferred(&mut self) {
        let mut events: Vec<(f64, RowKey, Option<usize>)> = Vec::new();
        for (key, row) in &self.rows {
            events.extend(
                row.own
                    .iter()
                    .map(|l| (self.layers[*l].seq, key.clone(), Some(*l))),
            );
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        events.extend(self.manifest_repeats());
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut pending = Pending::new();
        for (at, key, layer) in events {
            match layer.filter(|l| self.layers[*l].source == Source::Ext) {
                Some(l) => {
                    let base = after(&self.base_of(l), '.').to_owned();
                    pending
                        .entry(key.0.clone())
                        .or_default()
                        .insert(key.1, base);
                }
                None => self.cascade(&key, at, &mut pending),
            }
        }
        let mut tables: Vec<String> = pending.keys().cloned().collect();
        tables.sort_by(|a, b| match (is_digits(a), is_digits(b)) {
            (true, true) => (a.trim_start_matches('0').len(), a.trim_start_matches('0'))
                .cmp(&(b.trim_start_matches('0').len(), b.trim_start_matches('0'))),
            (x, y) => y.cmp(&x).then_with(|| a.cmp(b)),
        });
        for table in tables {
            loop {
                let names: Vec<String> = pending[&table].keys().cloned().collect();
                if names.is_empty() {
                    break;
                }
                let mut linked = false;
                for name in names.into_iter().rev() {
                    if pending[&table].contains_key(&name) {
                        linked |= self.link_pending(&(table.clone(), name), None, &mut pending);
                    }
                }
                if !linked {
                    break;
                }
            }
        }
        for (table, waiting) in pending {
            for name in waiting.into_keys() {
                if let Some(row) = self.rows.get_mut(&(table.clone(), name)) {
                    row.link = Link::Unlinked;
                }
            }
        }
    }

    /// A file the manifest lists more than once is loaded again at every later entry; each row it
    /// touches gets the cascade again there, after every earlier entry's layers.
    fn manifest_repeats(&self) -> Vec<(f64, RowKey, Option<usize>)> {
        let order: Vec<&str> = self
            .manifest
            .values()
            .filter_map(|e| {
                e.as_map()
                    .and_then(|m| m.get("Path"))
                    .and_then(Value::as_str)
            })
            .collect();
        let mut first: IndexMap<&str, usize> = IndexMap::new();
        for (i, f) in order.iter().enumerate() {
            first.entry(f).or_insert(i);
        }
        let mut by_file: IndexMap<&str, Vec<(f64, RowKey, usize)>> = IndexMap::new();
        for (key, row) in &self.rows {
            for &l in &row.own {
                let file = self.layers[l].file.as_str();
                if let Some((f, _)) = first.get_key_value(file) {
                    by_file
                        .entry(f)
                        .or_default()
                        .push((self.layers[l].seq, key.clone(), l));
                }
            }
        }
        let mut out = Vec::new();
        for (position, file) in order.iter().enumerate() {
            if first[file] == position {
                continue;
            }
            let earlier = by_file.iter().filter(|(f, _)| first[**f] < position);
            let before = earlier
                .flat_map(|(_, es)| es.iter().map(|e| e.0))
                .reduce(f64::max)
                .unwrap_or(0.0);
            for (_, key, l) in by_file.get(file).into_iter().flatten() {
                if self.layers[*l].source != Source::Ext {
                    out.push((before + 0.5, key.clone(), None));
                }
            }
        }
        out
    }

    fn cascade(&mut self, key: &RowKey, seq: f64, pending: &mut Pending) {
        let entries: Vec<(String, String)> = pending
            .get(&key.0)
            .map(|w| w.iter().map(|(a, b)| (a.clone(), b.clone())).collect())
            .unwrap_or_default();
        for (ext_name, base_name) in entries {
            if base_name == key.1
                && pending
                    .get(&key.0)
                    .is_some_and(|w| w.contains_key(&ext_name))
            {
                let ext = (key.0.clone(), ext_name);
                self.link_pending(&ext, Some(seq), pending);
                self.cascade(&ext, seq, pending);
            }
        }
    }

    /// Links a pending row against its base's layers as of `seq` (None: the final layers).
    fn link_pending(&mut self, key: &RowKey, seq: Option<f64>, pending: &mut Pending) -> bool {
        let Some(waiting) = pending.get_mut(&key.0) else {
            return false;
        };
        let Some(base_name) = waiting.get(&key.1).cloned() else {
            return false;
        };
        if base_name.is_empty() || waiting.contains_key(&base_name) {
            return false;
        }
        let loaded: Vec<usize> = self.rows[key]
            .own
            .iter()
            .copied()
            .filter(|l| seq.is_none_or(|s| self.layers[*l].seq <= s))
            .collect();
        let Some(&ext) = loaded
            .iter()
            .rev()
            .find(|l| self.layers[**l].source == Source::Ext)
        else {
            return false;
        };
        let base = self.base_of(ext);
        let stack = match self.find_base(before(&base, '.'), &base_name) {
            Some(target) => self.stack(&target, seq),
            None => Vec::new(),
        };
        if stack.is_empty() {
            return false;
        }
        // a base layer with a Base key of its own is skipped, unless it is an EXT layer
        let inherited: Vec<usize> = stack
            .into_iter()
            .filter(|l| {
                self.layers[*l].source == Source::Ext
                    || !self.layers[*l].values.contains_key("Base")
            })
            .collect();
        for l in loaded {
            self.resolve_operators(l, &inherited);
        }
        let row = &mut self.rows[key];
        row.link = seq.map_or(Link::EndOfLoad, Link::At);
        row.inherited = inherited;
        waiting.shift_remove(&key.1);
        true
    }
}
