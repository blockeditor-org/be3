use std::collections::BTreeMap;

use be_block_commit::CommitId;
use be_block_content::{LiveEdit, history::Stepped};

/// The undo steps a replica hands the one opened again in its place (`Replica::carry`). Local
/// edits are given that one again, under the numbers they had: what they did to the steps is
/// done here already.
pub(super) struct Past<C: LiveEdit, H> {
    pub(super) history: H,
    pub(super) stepped: BTreeMap<u64, Stepped<C::Op>>,
    /// The last local edit the steps hold.
    pub(super) through: u64,
    /// The order whose positions the steps name, how often it had restarted, and how far it was
    /// applied.
    pub(super) order: u64,
    pub(super) restarts: u64,
    pub(super) applied: u64,
    /// The sequence and commit it was sealed at last and the session state there, and how far the
    /// order held this origin's edits.
    pub(super) sealed: (u64, Option<CommitId>, Vec<u8>),
    pub(super) own: u64,
    /// Whether the content has session state, so that the steps may name positions in it.
    pub(super) positions: bool,
}
