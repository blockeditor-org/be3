use be_block_commit::CommitId;
use be_block_session::Resume;
use be_block_store::{CommitStore, Descent, MergeBase, ObjectStore, SharedEntries, StoreError};

#[cfg(test)]
mod tests;

/// How far `heads` hold edits the server never answered, each origin's.
pub(crate) fn unanswered<S: ObjectStore>(
    commits: &CommitStore<S>,
    heads: [Option<CommitId>; 2],
) -> Result<Vec<(u64, u64)>, StoreError> {
    let mut held = Vec::new();
    for head in heads.into_iter().flatten() {
        held.extend(commits.unanswered(head)?);
    }
    let mut held: Vec<_> = held
        .iter()
        .map(|held| (held.origin, held.through))
        .collect();
    held.sort_unstable();
    held.dedup();
    Ok(held)
}

/// How `local`, the head a replica is on, relates to `remote`, the server's. `left` is the
/// newest commit in `local`'s history the server took (`Peer::left_head`): `local` itself once it
/// was published, else the head it was built on. Past what the server thinned away of the
/// remote head's history (one commit a minute in a block's first hour), the remote head was
/// made on it, so a merge is based there, as a merge base walk falls back; with none, on
/// nothing. A merge comes with the entries both sides count that its base lacks, if any
/// (`MergeBase::Replayed`): the host replays them, and answers the replica with the base they
/// make.
pub(crate) fn resume<S: ObjectStore>(
    commits: &CommitStore<S>,
    local: Option<CommitId>,
    remote: Option<CommitId>,
    left: Option<CommitId>,
) -> Result<(Resume, Option<SharedEntries>), StoreError> {
    let unanswered = || unanswered(commits, [local, remote]);
    let ahead = |to| {
        let unanswered = unanswered()?;
        Ok::<_, StoreError>(Resume::FastForward { to, unanswered })
    };
    let resume = match (local, remote) {
        (None, None) => Resume::Empty,
        (None, Some(remote)) => ahead(remote)?,
        (Some(local), None) => Resume::Publish { from: local },
        (Some(local), Some(remote)) if local == remote => Resume::UpToDate,
        (Some(local), Some(remote)) => {
            if commits.is_ancestor(local, remote)? == Descent::Yes {
                return Ok((ahead(remote)?, None));
            }
            if commits.is_ancestor(remote, local)? == Descent::Yes {
                return Ok((Resume::Publish { from: local }, None));
            }
            let (base, shared) = match commits.common_ancestor(local, remote, left)? {
                // The remote head holds all of `local`, which the server took and thinned away
                // of its history, or which holds only what the server's order does.
                MergeBase::Base(base) if base == local && left == Some(local) => {
                    return Ok((ahead(remote)?, None));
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
                unanswered: unanswered()?,
            };
            return Ok((merge, shared));
        }
    };
    Ok((resume, None))
}
