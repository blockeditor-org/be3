use be_block_commit::{Commit, CommitKind, SealedThrough};
use be_block_store::{ContentKey, Keyring, MemoryStore, Vault};
use be_lib_parts::ChunkerConfig;
use uuid::Uuid;

use super::*;

mod resuming_beside_a_seal_that_keeps_the_same_stash_merges_from_the_lesser;
mod resuming_only_merges_when_history_actually_diverged;
mod resuming_past_thinned_history_merges_on_the_head_it_was_on;

const CONTENT: Uuid = Uuid::from_u128(0x7465_7874);
const AUTHOR: Uuid = Uuid::from_u128(0xa170);
const KEY: Uuid = Uuid::from_u128(0x6b65);

/// `crate::resume`, of heads whose merge needs nothing replayed on its base.
fn resume(
    commits: &CommitStore<MemoryStore>,
    local: Option<CommitId>,
    remote: Option<CommitId>,
    left: Option<CommitId>,
) -> Result<Resume, StoreError> {
    let (resume, shared) = super::resume(commits, local, remote, left)?;
    assert_eq!(shared, None);
    Ok(resume)
}

fn commits() -> CommitStore<MemoryStore> {
    CommitStore::new(
        Vault::new(MemoryStore::new(), {
            let keys = Keyring::new();
            keys.insert(KEY, ContentKey::from_bytes([3; 32]), uuid::Uuid::nil());
            keys
        })
        .with_chunker(ChunkerConfig::SMALL),
    )
}

fn write(
    commits: &CommitStore<MemoryStore>,
    text: &str,
    time: i64,
    parent: Option<CommitId>,
) -> CommitId {
    commits
        .write(
            KEY,
            CONTENT,
            text.as_bytes(),
            AUTHOR,
            time,
            parent,
            Vec::new(),
        )
        .unwrap()
}

fn merged(
    commits: &CommitStore<MemoryStore>,
    text: &str,
    time: i64,
    parents: Vec<CommitId>,
) -> CommitId {
    let manifest = commits
        .vault()
        .write(KEY, CONTENT, text.as_bytes())
        .unwrap();
    commits
        .put(
            KEY,
            &Commit::new(manifest, AUTHOR, time).with_parents(parents),
        )
        .unwrap()
}
