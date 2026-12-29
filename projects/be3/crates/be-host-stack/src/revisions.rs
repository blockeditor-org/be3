use std::sync::{Arc, PoisonError};

use std::sync::Mutex;

use be_block_client::{ClientError, Peer};
use be_block_commit::CommitId;
use be_block_content::unopened;
use be_sdk_api::Revision;
use be_sdk_type_api::Change;
use uuid::Uuid;

use super::{
    Content, Shared,
    replicas::Replicas,
    seen::{Edit, Unopened},
    worker::{Command, Store},
};

#[derive(Clone, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Preview {
    pub source: Uuid,
    pub root: Uuid,
    pub content: Option<Content>,
    pub released: bool,
    pub requested: bool,
}

pub fn source(block: Uuid) -> Option<Uuid> {
    super::with_seen(|shared| {
        shared
            .revision_previews
            .get(&block)
            .map(|preview| preview.source)
    })
    .flatten()
}

pub fn error(block: Uuid) -> Option<String> {
    super::with_seen(|shared| {
        shared
            .revision_previews
            .contains_key(&block)
            .then(|| Some(shared.unreadable.get(&block)?.told.clone()))
            .flatten()
    })
    .flatten()
}

pub fn released(block: Uuid) -> bool {
    super::with_seen(|shared| {
        shared
            .revision_previews
            .get(&block)
            .is_some_and(|preview| preview.released)
    })
    .unwrap_or(false)
}

pub fn load(alias: Uuid, source: Uuid, content_type: Uuid) {
    let wanted = super::with_seen(|shared| {
        shared.revision_previews.get(&alias).is_some_and(|preview| {
            !preview.released && preview.content.is_none() && !preview.requested
        })
    })
    .unwrap_or_default();
    if wanted {
        super::edit(vec![Edit::Requested(alias)]);
        super::send(Command::PreviewChild {
            alias,
            source,
            content_type,
        });
    }
}

pub(super) async fn load_child(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    alias: Uuid,
    source: Uuid,
    content_type: Uuid,
) {
    let result = async {
        let summary = peer
            .summary(source)
            .await
            .map_err(|error| error.to_string())?;
        if !summary.access.can_view() {
            return Err("You do not have permission to view this file.".to_owned());
        }
        let head = summary.head.ok_or("This file has no saved content.")?;
        let commit = peer
            .load_head(source, head)
            .await
            .map_err(|error| error.to_string())?;
        let bytes = peer
            .read_manifest(&commit.manifest)
            .await
            .map_err(|error| match error.misread() {
                Some(misread) => {
                    eprintln!("be-host: a past version of block {source} does not read: {error}");
                    unopened(Some(misread), false).to_owned()
                }
                None => error.to_string(),
            })?;
        be_block_type_host::is_known(content_type)
            .then(|| Content::new(content_type, bytes))
            .ok_or("This file cannot be previewed.".to_owned())
    }
    .await;
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.reach_dirty.insert(source);
    if let Some(preview) = held.revision_previews.get_mut(&alias)
        && !preview.released
    {
        match result {
            Ok(content) => preview.content = Some(content),
            Err(told) => {
                let damaged = false;
                let unopened = Unopened {
                    told,
                    damaged,
                    gone: false,
                };
                held.unreadable.insert(alias, unopened);
            }
        }
        held.touch(alias);
    }
}

pub fn alias(parent: Uuid, block: Uuid) -> Uuid {
    let Some((root, aliased)) = super::with_seen(|shared| {
        let root = shared.revision_previews.get(&parent)?.root;
        Some((root, shared.preview_aliases.get(&(root, block)).copied()))
    })
    .flatten() else {
        return block;
    };
    if let Some(id) = aliased {
        return id;
    }
    let id = Uuid::new_v4();
    super::edit(vec![Edit::Alias { root, block, id }]);
    id
}

pub fn release(root: Uuid) {
    super::edit(vec![Edit::Release(root)]);
}

pub fn collect_released(release: impl FnOnce(&[Uuid])) {
    let ids = super::with_seen(|shared| shared.released_previews.clone()).unwrap_or_default();
    if ids.is_empty() {
        return;
    }
    release(&ids);
    super::edit(vec![Edit::Collected(ids)]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum Asked {
    List,
    Preview([u8; 32]),
    Restore([u8; 32]),
}

#[derive(Debug, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum Answered {
    Listed(Result<Vec<Revision>, String>),
    Previewed(Result<Uuid, String>),
    Restored(Result<(), String>),
}

pub fn request(block: Uuid, request: Asked, reply: impl FnOnce(Answered) + Send + 'static) {
    let refused = crate::replies::NO_STACK.to_owned();
    let refusal = match &request {
        Asked::List => Answered::Listed(Err(refused)),
        Asked::Preview(_) => Answered::Previewed(Err(refused)),
        Asked::Restore(_) => Answered::Restored(Err(refused)),
    };
    super::send(Command::Revision {
        block,
        request,
        reply: crate::replies::expect_or(reply, move || refusal),
    });
}

pub(super) async fn run(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    request: Asked,
) -> Answered {
    match request {
        Asked::List => Answered::Listed(list(peer, block).await),
        Asked::Preview(commit) => {
            Answered::Previewed(perform(peer, replicas, shared, block, commit, false).await)
        }
        Asked::Restore(commit) => Answered::Restored(
            perform(peer, replicas, shared, block, commit, true)
                .await
                .map(drop),
        ),
    }
}

pub(super) async fn list(peer: &Arc<Peer<Store>>, block: Uuid) -> Result<Vec<Revision>, String> {
    let summary = peer
        .summary(block)
        .await
        .map_err(|error| error.to_string())?;
    if !summary.access.can_view() {
        return Err("You do not have permission to view this file.".into());
    }
    let server = peer
        .history(block)
        .await
        .map_err(|error| error.to_string())?;
    let mut kept = Vec::new();
    for commit in peer.pending_commits(block) {
        if let Ok(loaded) = peer.load_reached(commit).await {
            kept.push((commit, loaded.time));
        }
    }
    Ok(listed(&server, &kept, peer.local_head(block)))
}

/// A block's version history to show: the server's (`server`), and the commits this device
/// keeps and has not sent yet (`kept`, with their times), which reach the server later with the
/// head where it is. Listed only from the server, it would show a commit before them as current
/// until something else listed it again. The current one is the head here (`local`) while this
/// device keeps commits, else the server's: a head here with nothing kept can only lag the
/// server's, when another device published since. Newest first by the time each commit says, as
/// `server` is whatever order its commits reached it in. So one kept here is listed where it will be
/// once it is sent, below the server's head if this device's clock was behind. `kept` is as they were
/// made, the oldest first.
pub(crate) fn listed(
    server: &[be_block_protocol::HistoryEntry],
    kept: &[(CommitId, i64)],
    local: Option<CommitId>,
) -> Vec<Revision> {
    let local = local.filter(|_| !kept.is_empty());
    let is_current = |commit: CommitId, server_head: bool| match local {
        Some(local) => commit == local,
        None => server_head,
    };
    let mut revisions: Vec<Revision> = server
        .iter()
        .map(|entry| Revision {
            commit: *entry.commit.hash().as_bytes(),
            time: entry.time,
            current: is_current(entry.commit, entry.head),
        })
        .collect();
    for (commit, time) in kept {
        let id = *commit.hash().as_bytes();
        if !revisions.iter().any(|revision| revision.commit == id) {
            // Ahead of what shares its time, as it was made after it.
            let newer = revisions.partition_point(|revision| revision.time > *time);
            revisions.insert(
                newer,
                Revision {
                    commit: id,
                    time: *time,
                    current: is_current(*commit, false),
                },
            );
        }
    }
    revisions
}

async fn perform(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    commit: [u8; 32],
    restore: bool,
) -> Result<Uuid, String> {
    let summary = peer
        .summary(block)
        .await
        .map_err(|error| error.to_string())?;
    if !summary.access.can_view() {
        return Err("You do not have permission to view this file.".into());
    }
    let commit = CommitId::from_hash(be_lib_parts::Hash::from_bytes(commit));
    let conflicted = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        super::conflicts::is_side(&held, block, commit)
    };
    let entries = match conflicted {
        true => Vec::new(),
        false => peer
            .history(block)
            .await
            .map_err(|error| error.to_string())?,
    };
    if !conflicted && !entries.iter().any(|entry| entry.commit == commit) {
        return Err("This revision is no longer available.".into());
    }
    let saved = peer
        .load_head(block, commit)
        .await
        .map_err(|error| error.to_string())?;
    if saved.manifest.content_type != summary.content_type {
        return Err("The revision has a different file type.".into());
    }
    let bytes = peer
        .read_manifest(&saved.manifest)
        .await
        .map_err(|error| error.to_string())?;
    if !restore {
        let content = be_block_type_host::is_known(summary.content_type)
            .then(|| Content::new(summary.content_type, bytes))
            .ok_or("This revision cannot be previewed.")?;
        let id = Uuid::new_v4();
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.preview_aliases.insert((id, block), id);
        held.revision_previews.insert(
            id,
            Preview {
                source: block,
                root: id,
                content: Some(content),
                released: false,
                requested: false,
            },
        );
        return Ok(id);
    }
    if !summary.access.can_edit() {
        return Err("You do not have permission to restore this file.".into());
    }
    if !replicas.is_open(block) {
        return Err("Open this file before restoring a revision.".into());
    }
    if replicas.not_yet(block) {
        return Err(ClientError::NotYet(block).to_string());
    }
    // The state being replaced is kept as a bookmark, so pruning never takes it; what the
    // order does not hold yet the replica stashes under the restore.
    replicas
        .bookmark((peer, shared), block, "Before restoring")
        .await;
    replicas
        .change((peer, shared), block, Change::Replace(bytes))
        .await;
    Ok(Uuid::nil())
}
