use std::{collections::HashMap, hash::Hash};

use be_block_commit::CommitId;
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, KeySet};
use be_block_store::StoreError;
use uuid::Uuid;

use super::{
    KeptLog, Listing, Op, Refs, Row, State, Table, WrapKey, kept_logs, kept_ops::KeptKey,
    kept_rows::KeptWrapped, kept_as, outbox_row, row,
};

/// Changes to what `Refs` holds, written to the database in one commit however many they are
/// (`write`). Memory has each at once, so no one else may run between the first and the write,
/// and lets go of them all if the database refuses them.
#[must_use]
pub struct Batch<'a> {
    refs: &'a Refs,
    rows: Vec<Row>,
    /// What takes each change back in memory, in the order they were made.
    before: Vec<Before>,
}

type Before = Box<dyn FnOnce(&mut State) + Send>;

/// Puts back what `map` held at `key`.
fn restore<K: Eq + Hash + Send + 'static, V: Send + 'static>(
    key: K,
    held: Option<V>,
    map: fn(&mut State) -> &mut HashMap<K, V>,
) -> Before {
    Box::new(move |state| {
        match held {
            Some(value) => map(state).insert(key, value),
            None => map(state).remove(&key),
        };
    })
}

impl Refs {
    pub fn batch(&self) -> Batch<'_> {
        Batch {
            refs: self,
            rows: Vec::new(),
            before: Vec::new(),
        }
    }
}

impl Batch<'_> {
    pub fn write(self) -> Result<(), StoreError> {
        let refs = self.refs;
        refs.write(self.rows).inspect_err(|_| {
            let mut state = refs.state.lock().unwrap();
            for before in self.before.into_iter().rev() {
                before(&mut state);
            }
        })
    }

    /// Puts `ops` in the outbox, answering the sequence of each.
    pub fn push(&mut self, ops: Vec<Op>) -> Vec<u64> {
        let mut state = self.refs.state.lock().unwrap();
        ops.into_iter()
            .map(|op| {
                let sequence = state.take();
                // It may be made in one of them (`Refs::stuck`).
                if op.creates() && !state.outbox.damaged.is_empty() {
                    state.unsent_revision += 1;
                }
                self.rows.push(outbox_row(sequence, &op));
                state.outbox.insert(sequence, op);
                self.before.push(Box::new(move |state| {
                    state.outbox.remove(&sequence);
                }));
                sequence
            })
            .collect()
    }

    pub fn add_keys(&mut self, set: &KeySet) {
        let mut state = self.refs.state.lock().unwrap();
        for key in &set.keys {
            let held = state.keys.insert(key.id, *key);
            if held != Some(*key) {
                let before = restore(key.id, held, |state| &mut state.keys);
                self.before.push(before);
                self.rows
                    .push(row!(Table::Key, &key.id, &kept_as::<KeptKey, _>(key)));
            }
        }
        for wrap in &set.wrapped {
            let slot = (wrap.key, wrap.wrapped_by);
            if state.wraps.get(&slot).is_some_and(|(_, held)| held == wrap) {
                continue;
            }
            let sequence = state.take();
            let key = WrapKey {
                key: wrap.key,
                wrapped_by: wrap.wrapped_by,
            };
            let wrap = wrap.clone();
            let kept = KeptWrapped {
                sequence,
                wrap: wrap.clone(),
            };
            self.rows.push(row!(Table::Wrap, &key, &kept));
            let held = state.wraps.insert(slot, (sequence, wrap));
            self.before
                .push(restore(slot, held, |state| &mut state.wraps));
        }
    }

    /// Keeps a block made here, in `listing` if this device knows what that lists: it fetched it,
    /// or it is of a block whose own creation still waits here, which holds only what is made in
    /// it here. Else the listing stays unknown, not one of this block alone.
    pub fn add_to_listing(&mut self, listing: Listing, summary: &BlockSummary) {
        let mut state = self.refs.state.lock().unwrap();
        let id = summary.id;
        let held = state.summaries.get(&id).cloned();
        let listed = state.listings.get(&listing).map(|held| held.contains(&id));
        let made_here = match listing {
            Listing::Children(BlockParent::Block(parent)) => {
                state.outbox.of(parent).any(|(_, op)| op.creates())
            }
            _ => false,
        };
        self.before.push(Box::new(move |state| {
            // Of what goes no row was written.
            let rows = &mut Vec::new();
            match held {
                Some(held) => state.keep(held, rows),
                None => {
                    state.drop_summary(id);
                }
            }
            match listed {
                None => {
                    state.listings.remove(&listing);
                }
                Some(false) => Refs::leave_listing(state, listing, id, rows),
                Some(true) => {}
            }
        }));
        Refs::put(&mut state, summary, &mut self.rows);
        if listed.is_some() || made_here {
            Refs::join_listing(&mut state, listing, summary.id, &mut self.rows);
        }
    }

    pub fn set_head(&mut self, block: Uuid, head: CommitId) {
        let held = self.refs.state.lock().unwrap().heads.insert(block, head);
        if held != Some(head) {
            self.before
                .push(restore(block, held, |state| &mut state.heads));
            self.rows.push(row!(Table::Head, &block, &head));
        }
    }

    /// Keeps the log of a block made here, of which none was kept (`Refs::keep_log`).
    pub fn keep_new_log(&mut self, block: Uuid, kept: KeptLog) {
        let mut state = self.refs.state.lock().unwrap();
        self.rows
            .extend(kept_logs::rows(block, state.logs.get(&block), &kept));
        let held = state.logs.insert(block, kept);
        self.before
            .push(restore(block, held, |state| &mut state.logs));
    }
}
