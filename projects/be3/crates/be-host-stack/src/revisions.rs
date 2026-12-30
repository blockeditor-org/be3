use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError};

use std::sync::Mutex;

use be_block_client::{ClientError, Peer};
use be_block_commit::{CommitId, CommitKind};
use be_block_content::unopened;
use be_block_protocol::{BlockSummary, HistoryEntry};
use be_sdk_api::Revision;
use uuid::Uuid;

use super::{
    Content, Request, Shared,
    calls::{LoopAsk, from_loop},
    files::same_organization,
    replies::STOPPED,
    seen::{Edit, Unopened},
    worker::{Store, not_done, reach_may_change, tell_not_done},
};

#[derive(Clone, PartialEq)]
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
        let ask = LoopAsk::on("preview child", source);
        drop(from_loop(ask, async move |here, reply| {
            let (peer, shared) = (Arc::clone(here.peer), Arc::clone(here.shared));
            here.loops.tasks.spawn(async move {
                load_child(&peer, &shared, alias, source, content_type).await;
                reply.send(Ok(()));
                crate::changes::wake();
            });
        }));
    }
}

async fn load_child(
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

/// `block`'s version history, newest first, which waits on the server beside the loop.
pub fn list(block: Uuid) -> impl Request<Result<Vec<Revision>, String>> {
    from_loop(LoopAsk::on("revision", block), async move |here, reply| {
        let (peer, shared) = (Arc::clone(here.peer), Arc::clone(here.shared));
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .listing_revisions += 1;
        here.loops.tasks.spawn(async move {
            // Counted as out of step (`listing_revisions`), not awaited.
            be_block_client::out_of_step(async {
                let (listed, lacking) = match history(&peer, block).await {
                    Ok((listed, lacking)) => (Ok(listed), lacking),
                    Err(error) => (Err(error), Vec::new()),
                };
                reply.send(listed);
                crate::changes::wake();
                more_read(&peer, &shared, block, lacking).await;
            })
            .await;
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .listing_revisions -= 1;
            crate::changes::wake();
        });
    })
}

/// Shows what `block` held at `commit`: the block whose content it is.
pub fn preview(block: Uuid, commit: [u8; 32]) -> impl Request<Result<Uuid, String>> {
    let ask = LoopAsk::on("revision", block);
    from_loop(ask, async move |here, reply| {
        let (peer, shared) = (Arc::clone(here.peer), Arc::clone(here.shared));
        here.loops.tasks.spawn(async move {
            let read = read(&peer, &shared, block, commit).await;
            reply.send(read.and_then(|(summary, bytes)| shown(&shared, &summary, bytes)));
            reach_may_change(&shared, block);
            crate::changes::wake();
        });
    })
}

/// Shows `bytes`, which the block `of` once held: the block whose content they are.
fn shown(shared: &Mutex<Shared>, of: &BlockSummary, bytes: Vec<u8>) -> Result<Uuid, String> {
    let content = be_block_type_host::is_known(of.content_type)
        .then(|| Content::new(of.content_type, bytes))
        .ok_or("This revision cannot be previewed.")?;
    let id = Uuid::new_v4();
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.preview_aliases.insert((id, of.id), id);
    held.revision_previews.insert(
        id,
        Preview {
            source: of.id,
            root: id,
            content: Some(content),
            released: false,
            requested: false,
        },
    );
    Ok(id)
}

/// `LoopAsk::asked_for` of a restore.
const RESTORED: (&str, &str) = ("The older version", "restored");

/// Puts what `block` held at `commit` in place of what it holds, which is kept, with what is typed
/// until then: it waits for that to be ordered, and for no other call of the server's.
pub fn restore(block: Uuid, commit: [u8; 32]) -> impl Request<Result<(), String>> {
    let asked_for = Some(RESTORED);
    // About no block, so the lane may hold this one.
    let ask = LoopAsk {
        asked_for,
        ..LoopAsk::of("revision")
    };
    let read = from_loop(ask, async move |here, reply| {
        let (peer, shared) = (Arc::clone(here.peer), Arc::clone(here.shared));
        here.loops.tasks.spawn(async move {
            let read = read(&peer, &shared, block, commit).await;
            not_done(&shared, asked_for, false);
            reply.send(
                read.and_then(|(summary, bytes)| match summary.access.can_edit() {
                    true => Ok(bytes),
                    false => Err("You do not have permission to restore this file.".to_owned()),
                }),
            );
            reach_may_change(&shared, block);
            crate::changes::wake();
        });
    });
    let open = same_organization();
    async move {
        let mut step = Restore {
            bytes: read.await?,
            kept: None,
        };
        loop {
            if !open() {
                tell_not_done(RESTORED, false);
                return Err(STOPPED.to_owned());
            }
            match restore_step(block, step).await? {
                Some(next) => step = next,
                None => return Ok(()),
            }
        }
    }
}

/// A restore of what `bytes` hold.
struct Restore {
    bytes: Vec<u8>,
    /// How many edits were made here as what it replaces was kept (`Replicas::edits`).
    kept: Option<u64>,
}

/// Keeps what `block` holds as a bookmark, which no pruning takes, and answers the step after it; or,
/// where nothing was typed since that, replaces it. The loop starts each and waits for neither, as
/// both need the server.
fn restore_step(block: Uuid, step: Restore) -> impl Request<Result<Option<Restore>, String>> {
    let ask = LoopAsk {
        asked_for: Some(RESTORED),
        after_order: true,
        ..LoopAsk::on("restore", block)
    };
    from_loop(ask, async move |here, reply| {
        let replicas = here.replicas;
        let Some(edits) = replicas.edits(block) else {
            let closed = "Open this file before restoring a revision.";
            return reply.send(Err(closed.to_owned()));
        };
        if replicas.not_yet(block) {
            return reply.send(Err(ClientError::NotYet(block).to_string()));
        }
        if step.kept == Some(edits) {
            match replicas.replace(block, step.bytes) {
                Ok(replaced) => here.loops.tasks.spawn(async move {
                    replaced.await;
                    reply.send(Ok(None));
                    crate::changes::wake();
                }),
                Err(why) => reply.send(Err(why.to_owned())),
            }
            return;
        }
        let kept = replicas.bookmark(block, "Before restoring");
        let shared = Arc::clone(here.shared);
        here.loops.tasks.spawn(async move {
            kept.await;
            not_done(&shared, Some(RESTORED), false);
            reply.send(Ok(Some(Restore {
                kept: Some(edits),
                ..step
            })));
            crate::changes::wake();
        });
    })
}

/// Reads `lacking`, what a listing of `block` left out (`history`), and says so once any of it came
/// (`Shared::versions_read`), for who shows the listing to ask again.
async fn more_read(
    peer: &Peer<Store>,
    shared: &Mutex<Shared>,
    block: Uuid,
    lacking: Vec<CommitId>,
) {
    let hashes: Vec<_> = lacking.iter().map(|commit| commit.hash()).collect();
    // What does not come is asked for by the next listing.
    let _ = peer.try_fetch_all(&hashes).await;
    if (lacking.into_iter()).any(|commit| peer.held_commit(block, commit).is_some()) {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        *held.versions_read.entry(block).or_default() += 1;
        held.touch(block);
    }
}

/// `block`'s versions as far as this device can tell, and the commits it lacks that say more of
/// them: names, and versions no listing of the server's names.
async fn history(
    peer: &Peer<Store>,
    block: Uuid,
) -> Result<(Vec<Revision>, Vec<CommitId>), String> {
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
    let mut revisions = listed(&server, &kept, peer.local_head(block));
    let mut lacking = HashSet::new();
    let mut held = |commit| {
        let held = peer.held_commit(block, commit);
        if held.is_none() {
            lacking.insert(commit);
        }
        held
    };
    let mut names: HashMap<CommitId, String> = HashMap::new();
    // A commit's name is sealed in it. The server prunes none that has one, so only those it keeps
    // so are read.
    let pinned: Vec<_> = server.iter().filter(|entry| entry.pinned).collect();
    let listed: HashSet<CommitId> = (server.iter().map(|entry| entry.commit))
        .chain(kept.iter().map(|(commit, _)| *commit))
        .collect();
    let mut sides = HashMap::new();
    for commit in (pinned.iter().map(|entry| entry.commit)).chain(kept.iter().map(|kept| kept.0)) {
        if let Some(CommitKind::Bookmark(name)) = held(commit).map(|commit| commit.kind) {
            names.insert(commit, name);
        }
    }
    // The server lists no commit another keeps beside the one it goes on, as what a replacement
    // replaced, which is a version too where it holds something of its own.
    for entry in pinned {
        let Some((before, beside)) = entry.parents.split_first() else {
            continue;
        };
        for side in beside.iter().filter(|side| !listed.contains(side)) {
            let read = (held(*side), held(*before), held(entry.commit));
            if let (Some(side_of), Some(before), Some(after)) = read
                && ![&before, &after]
                    .map(|other| &other.manifest)
                    .contains(&&side_of.manifest)
            {
                sides.insert(*side, side_of.time);
            }
        }
    }
    for (commit, time) in sides {
        insert(&mut revisions, commit, time, false);
    }
    for revision in &mut revisions {
        let name = names.remove(&commit_of(revision.commit));
        revision.name = name.filter(|name| !name.is_empty());
    }
    Ok((revisions, lacking.into_iter().collect()))
}

fn commit_of(commit: [u8; 32]) -> CommitId {
    CommitId::from_hash(be_lib_parts::Hash::from_bytes(commit))
}

/// Lists a commit this device knows of beside the server's, ahead of what shares its time, as it was
/// made after it.
fn insert(revisions: &mut Vec<Revision>, commit: CommitId, time: i64, current: bool) {
    let newer = revisions.partition_point(|revision| revision.time > time);
    let revision = Revision {
        commit: *commit.hash().as_bytes(),
        time,
        current,
        name: None,
    };
    revisions.insert(newer, revision);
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
    server: &[HistoryEntry],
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
            name: None,
        })
        .collect();
    for (commit, time) in kept {
        let id = *commit.hash().as_bytes();
        if !revisions.iter().any(|revision| revision.commit == id) {
            insert(&mut revisions, *commit, *time, is_current(*commit, false));
        }
    }
    revisions
}

/// `block`'s summary and what it held at `commit`, one of its versions.
async fn read(
    peer: &Peer<Store>,
    shared: &Mutex<Shared>,
    block: Uuid,
    commit: [u8; 32],
) -> Result<(BlockSummary, Vec<u8>), String> {
    let summary = peer
        .summary(block)
        .await
        .map_err(|error| error.to_string())?;
    if !summary.access.can_view() {
        return Err("You do not have permission to view this file.".into());
    }
    let commit = commit_of(commit);
    let conflicted = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        super::conflicts::is_side(&held, block, commit)
    };
    // What this device has yet to send is listed too (`history`).
    let held = conflicted || peer.pending_commits(block).contains(&commit);
    if !held {
        let history = peer.history(block).await;
        let listed = history.map_err(|error| error.to_string())?;
        let keeps = |entry: &HistoryEntry| entry.pinned && entry.parents.contains(&commit);
        if !(listed.iter()).any(|entry| entry.commit == commit || keeps(entry)) {
            return Err("This revision is no longer available.".into());
        }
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
    Ok((summary, bytes))
}
