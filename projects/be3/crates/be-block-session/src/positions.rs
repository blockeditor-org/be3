use be_block_commit::CommitId;
use be_wasm_schema::Schema;

/// What the positions of a session's content are counted from. A commit holds none: loaded
/// afresh, its content counts them anew, so the same position names other text in content loaded
/// from another commit, or loaded again as the session started over. What was made on content of
/// other positions is carried over (`LiveEdit::carry_over`), never applied as it is.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Positions {
    /// The commit last loaded afresh, none for a block that had none.
    pub commit: Option<CommitId>,
    /// How many times the session started over before.
    pub restarts: u64,
}
