use std::collections::BTreeMap;

use be_block_content::{LiveEdit, history::Stepped};

/// The undo steps a replica hands the one opened again in its place (`Replica::carry`). Local
/// edits are given that one again, under the numbers they had: what they did to the steps is
/// done here already.
pub(super) struct Past<C: LiveEdit, H> {
    pub(super) history: H,
    pub(super) stepped: BTreeMap<u64, Stepped<C::Op>>,
    /// The local edits the steps hold: those after `from`, through this one.
    pub(super) from: u64,
    pub(super) through: u64,
    /// The order the steps were made in, how far it was applied, and how far it held this origin's
    /// edits.
    pub(super) order: u64,
    pub(super) applied: u64,
    pub(super) own: u64,
}
