use be_block_commit::CommitId;
#[cfg(feature = "store")]
use be_block_commit::{CommitStore, Descent, MergeBase, SharedEntries};
#[cfg(feature = "store")]
use be_block_store::{ObjectStore, StoreError};

#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum Resume {
    Empty,
    UpToDate,
    FastForward {
        to: CommitId,
    },
    Publish {
        from: CommitId,
    },
    Merge {
        base: Option<CommitId>,
        ours: CommitId,
        theirs: CommitId,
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
}

/// How `local`, the head a replica is on, relates to `remote`, the server's. `left` is the
/// newest commit in `local`'s history the server took (`Peer::left_head`): `local` itself once it
/// was published, else the head it was built on. Past what the server thinned away of the
/// remote head's history (one commit a minute in a block's first hour), the remote head was
/// made on it, so a merge is based there, as a merge base walk falls back; with none, on
/// nothing. A merge comes with the entries both sides count that its base lacks, if any
/// (`MergeBase::Replayed`): the host replays them, and answers the replica with the base they
/// make.
#[cfg(feature = "store")]
pub fn resume<S: ObjectStore>(
    commits: &CommitStore<S>,
    local: Option<CommitId>,
    remote: Option<CommitId>,
    left: Option<CommitId>,
) -> Result<(Resume, Option<SharedEntries>), StoreError> {
    let resume = match (local, remote) {
        (None, None) => Resume::Empty,
        (None, Some(remote)) => Resume::FastForward { to: remote },
        (Some(local), None) => Resume::Publish { from: local },
        (Some(local), Some(remote)) if local == remote => Resume::UpToDate,
        (Some(local), Some(remote)) => {
            if commits.is_ancestor(local, remote)? == Descent::Yes {
                return Ok((Resume::FastForward { to: remote }, None));
            }
            if commits.is_ancestor(remote, local)? == Descent::Yes {
                return Ok((Resume::Publish { from: local }, None));
            }
            let (base, shared) = match commits.common_ancestor(local, remote, left)? {
                // The remote head holds all of `local`, which the server took and thinned away
                // of its history, or which holds only what the server's order does.
                MergeBase::Base(base) if base == local && left == Some(local) => {
                    return Ok((Resume::FastForward { to: remote }, None));
                }
                MergeBase::Behind => return Ok((Resume::Publish { from: local }, None)),
                MergeBase::Base(base) => (Some(base), None),
                MergeBase::Replayed { on, shared } => (on, Some(shared)),
                MergeBase::Unreached => (left, None),
                MergeBase::Unrelated => (None, None),
            };
            let merge = Resume::Merge {
                base,
                ours: local,
                theirs: remote,
            };
            return Ok((merge, shared));
        }
    };
    Ok((resume, None))
}
