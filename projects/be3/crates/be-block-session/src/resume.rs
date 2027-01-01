use be_block_commit::CommitId;

#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum Resume {
    Empty,
    UpToDate,
    FastForward {
        to: CommitId,
        /// How far that holds edits of an origin the server never answered, which the order may
        /// yet number (be-block-commit's `Commit::unanswered`): merged with it, the content has
        /// them.
        unanswered: Vec<(u64, u64)>,
    },
    Publish {
        from: CommitId,
    },
    Merge {
        base: Option<CommitId>,
        ours: CommitId,
        theirs: CommitId,
        /// As `FastForward`'s, of either side.
        unanswered: Vec<(u64, u64)>,
    },
    /// The remote head's history holds a seal of the order the replica is in, which holds all it
    /// sealed: its news, not a head to merge. The host tells this by the commit's
    /// `sealed_through`.
    Sealed {
        commit: CommitId,
        through: u64,
        /// Whether this device numbered that order, offline; otherwise the server did.
        numbered_here: bool,
    },
    /// Both sides count entries of the order that this device cannot tell apart from the rest,
    /// which merged with `theirs` would count twice: nothing is merged. Commits that waited for
    /// the merge were set aside.
    Uncombined {
        theirs: CommitId,
    },
    /// The remote head was not the server's as the base was looked for, or moved meanwhile: the
    /// replica asks again after a while.
    Moved,
}
