use be_block_commit::CommitId;
use be_block_protocol::{BlockSummary, KeySet};
use be_block_store::StoreError;
use uuid::Uuid;

use super::{KeptLog, Listing, Op, Refs, Row, Table, encode_raw, kept_logs, row};

/// Changes to what `Refs` holds, written to the database in one commit however many they are
/// (`write`). Memory has each at once, so no one else may run between the first and the write.
pub struct Batch<'a> {
    refs: &'a Refs,
    rows: Vec<Row>,
}

impl Refs {
    pub fn batch(&self) -> Batch<'_> {
        Batch {
            refs: self,
            rows: Vec::new(),
        }
    }
}

impl Batch<'_> {
    pub fn write(self) -> Result<(), StoreError> {
        self.refs.write(self.rows)
    }

    /// Puts `ops` in the outbox, answering the sequence of each.
    pub fn push(&mut self, ops: Vec<Op>) -> Vec<u64> {
        let mut state = self.refs.state.lock().unwrap();
        ops.into_iter()
            .map(|op| {
                let sequence = state.take();
                self.rows
                    .push(row(Table::Outbox, sequence.to_be_bytes().to_vec(), &op));
                state.outbox.insert(sequence, op);
                sequence
            })
            .collect()
    }

    pub fn add_keys(&mut self, set: &KeySet) {
        let mut state = self.refs.state.lock().unwrap();
        for key in &set.keys {
            if state.keys.insert(key.id, *key) != Some(*key) {
                self.rows
                    .push(row(Table::Key, key.id.as_bytes().to_vec(), key));
            }
        }
        for wrap in &set.wrapped {
            let slot = (wrap.key, wrap.wrapped_by);
            if state.wraps.get(&slot).is_some_and(|(_, held)| held == wrap) {
                continue;
            }
            let sequence = state.take();
            let mut key = wrap.key.as_bytes().to_vec();
            key.extend(encode_raw(&wrap.wrapped_by));
            self.rows
                .push(row(Table::Wrap, key, &(sequence, wrap.clone())));
            state.wraps.insert(slot, (sequence, wrap.clone()));
        }
    }

    /// Adds a block made here to `listing`.
    pub fn add_to_listing(&mut self, listing: Listing, summary: &BlockSummary) {
        let mut state = self.refs.state.lock().unwrap();
        Refs::put(&mut state, summary, &mut self.rows);
        Refs::join_listing(&mut state, listing, summary.id, &mut self.rows);
    }

    pub fn set_head(&mut self, block: Uuid, head: CommitId) {
        if self.refs.state.lock().unwrap().heads.insert(block, head) != Some(head) {
            self.rows
                .push(row(Table::Head, block.as_bytes().to_vec(), &head));
        }
    }

    /// Keeps the log of a block made here, of which none was kept (`Refs::keep_log`).
    pub fn keep_new_log(&mut self, block: Uuid, kept: KeptLog) {
        let mut state = self.refs.state.lock().unwrap();
        self.rows
            .extend(kept_logs::rows(block, state.logs.get(&block), &kept));
        state.logs.insert(block, kept);
    }
}
