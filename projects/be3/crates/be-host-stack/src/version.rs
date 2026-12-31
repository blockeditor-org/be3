use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{Arc, PoisonError},
};

use std::{sync::Mutex, time::Duration};

use be_block_repository::{Action, Kept, Operation, View, Written, apart, is_apart, scope_mask};

use be_block_client::{ClientError, Peer, Saved, Write};
use be_block_commit::{ChangeId, Commit, CommitId, CommitKind, now_milliseconds};
use be_block_content::{
    BlockContent, BlockMetadata, Root,
    be_block_model::BlockRef,
    be_block_model::{Document, Model},
};
use be_block_graph::BlockParent;
use be_block_protocol::ErrorCode;
use be_block_repository::{Checkout, ConflictKind, MAIN_BRANCH, Repository};
use be_block_store::{Descent, MergeBase};
use be_block_vcs::{Entry, Side, Tree};
use be_lib_parts::{Hash, Manifest};
use be_sdk_api::{
    BlockIdRole, ConflictSide, VersionBranch, VersionChange, VersionChangeKind, VersionCommand,
    VersionCommit, VersionOperation, VersionStatus,
};
use uuid::Uuid;

use super::graph::{Graph, Owner, Query, Scope};
mod reach;
mod writing;

use super::worker::{Shared, Store, node_of};
pub(super) use reach::{Ctx, Here, LoopCall, LoopCalls, Reach};
use writing::{conflict_views, edited, keep, write_blocks};

const LOG_LENGTH: usize = 100;
/// How many levels of a block's history a write of it walks to find what it was last written as,
/// before it goes by what the change says it read as.
pub(crate) const MERGE_BASE_DEPTH: usize = 64;

/// How many commits each of those walks found and how many it reached, for a test to tell that it
/// stopped. A run of the whole test binary runs every test in one process,
/// so each test's harness starts it empty (`forget_counts`).
#[cfg(test)]
pub(crate) static WALKED: std::sync::Mutex<Vec<(usize, usize)>> = std::sync::Mutex::new(Vec::new());

#[derive(Clone, Default, PartialEq)]
pub struct VersionState {
    pub revision: u64,
    pub status: VersionStatus,
}

#[derive(Default)]
pub(super) struct Versions {
    objects: Objects,
    /// What the graph lists for statuses (`Owner::Version`): the subtrees of the followed
    /// checkouts' roots, and each block `followed` names, whose head moves the connection's
    /// `changes` then tells.
    listed: (BTreeSet<Uuid>, BTreeSet<Uuid>),
    /// What each watched checkout's status reads: the checkout, its repository and its root's
    /// subtree. Released when the checkout is no longer watched, and recomputed with its
    /// status, so blocks that left the subtree are let go (`reconcile`).
    followed: HashMap<Uuid, Followed>,
    statuses: Statuses,
    /// How many blocks each change of a branch not shown changed.
    unsaved: HashMap<CommitId, usize>,
    /// The watched checkouts something is still to be written of.
    owing: HashMap<Uuid, Owing>,
    /// The checkouts to have the loop finish (`Owing`).
    pub(super) unfinished: Vec<Uuid>,
}

/// The trees and commits version control read or wrote, by commit, which never change: one
/// cache for the loop's `Versions`, which computes the statuses, and each version command's in
/// the lane (`Served::version`), so neither reads again what the other holds. It keeps the
/// `TREES_KEPT` trees and `COMMITS_KEPT` commits used last.
#[derive(Clone, Default)]
pub(crate) struct Objects(Arc<Mutex<Held>>);

/// How many trees `Objects` keeps: a few for each followed checkout's status (its working
/// change, its branch's head and its upstream's) and what a command in the lane reads.
pub(crate) const TREES_KEPT: usize = 64;
/// How many commits `Objects` keeps; a commit is far smaller than a tree.
pub(crate) const COMMITS_KEPT: usize = 1024;

#[derive(Default)]
struct Held {
    trees: Recent<Tree>,
    commits: Recent<Commit>,
}

/// Values by commit, the least recently used let go once there are more than a limit. Eviction
/// scans every value, which at these limits costs less than keeping them in order.
struct Recent<V> {
    values: HashMap<CommitId, (V, u64)>,
    used: u64,
}

impl<V> Default for Recent<V> {
    fn default() -> Self {
        Self {
            values: HashMap::new(),
            used: 0,
        }
    }
}

impl<V: Clone> Recent<V> {
    fn get(&mut self, id: CommitId) -> Option<V> {
        self.used += 1;
        let (value, used) = self.values.get_mut(&id)?;
        *used = self.used;
        Some(value.clone())
    }

    fn put(&mut self, id: CommitId, value: V, limit: usize) {
        self.used += 1;
        self.values.insert(id, (value, self.used));
        if self.values.len() > limit
            && let Some(oldest) = self
                .values
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(id, _)| *id)
        {
            self.values.remove(&oldest);
        }
    }
}

/// How many times each tree and commit was read from the peer, whichever `Objects` keeps it,
/// for a test to tell that nothing was read twice. Like `WALKED`, each test's harness starts it
/// empty.
#[cfg(test)]
static READS: std::sync::Mutex<Option<HashMap<(&'static str, CommitId), usize>>> =
    std::sync::Mutex::new(None);

impl Objects {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn tree(&self, commit: CommitId) -> Option<Tree> {
        self.held().trees.get(commit)
    }

    pub(crate) fn commit(&self, commit: CommitId) -> Option<Commit> {
        self.held().commits.get(commit)
    }

    pub(crate) fn put_tree(&self, commit: CommitId, tree: Tree) {
        self.held().trees.put(commit, tree, TREES_KEPT);
    }

    pub(crate) fn put_commit(&self, id: CommitId, commit: Commit) {
        self.held().commits.put(id, commit, COMMITS_KEPT);
    }

    /// How many trees and commits it keeps.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> (usize, usize) {
        let held = self.held();
        (held.trees.values.len(), held.commits.values.len())
    }
}

#[cfg(test)]
fn count_read(what: &'static str, commit: CommitId) {
    let mut reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    *reads
        .get_or_insert_default()
        .entry((what, commit))
        .or_default() += 1;
}

/// Forgets what earlier tests counted (`READS`, `WALKED`), as a test's harness starts.
#[cfg(test)]
pub(crate) fn forget_counts() {
    *READS.lock().unwrap_or_else(PoisonError::into_inner) = None;
    WALKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

/// How many trees and commits version control read from the peer, and which more than once.
#[cfg(test)]
pub(crate) fn reads() -> (usize, Vec<(&'static str, CommitId)>) {
    let reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    let reads = reads.as_ref();
    (
        reads.map_or(0, |reads| reads.values().sum()),
        reads
            .into_iter()
            .flatten()
            .filter(|(_, count)| **count > 1)
            .map(|(read, _)| *read)
            .collect(),
    )
}

struct Followed {
    root: Option<Uuid>,
    blocks: HashSet<Uuid>,
    changes: Vec<CommitId>,
}

/// What is still to be written of a checkout: its blocks, as it shows another change, or a listing of
/// those edited where nobody finds them.
struct Owing {
    /// The turn still to be written (`Written::turn`), those blocks, and whether the server was
    /// there.
    found: (Option<Uuid>, Vec<(Uuid, CommitId)>, bool),
    since: Duration,
    /// Whether it was given to the loop to finish.
    given: bool,
}

/// How long a device that shows a checkout leaves it to the one that owes it a write.
const LEFT_TO_ANOTHER: Duration = Duration::from_secs(5);

/// Which watched statuses are current, and which could not be computed, by the inputs they
/// failed with: tried again when those inputs change, or, for a transient failure, when the
/// session's backoff comes due (`refresh`'s `retry`).
#[derive(Default)]
pub(crate) struct Statuses {
    computed: HashMap<Uuid, Signature>,
    failed: HashMap<Uuid, Failed>,
}

/// What `refresh` does with a watched block's status.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Due {
    /// It is current.
    Current,
    /// It failed with these inputs and is not tried again yet; `transient` when the backoff
    /// will try it.
    Waiting { transient: bool },
    /// Compute it.
    Compute,
}

impl Statuses {
    pub(crate) fn due(&self, block: Uuid, signature: Signature, retry: bool) -> Due {
        if self.computed.get(&block) == Some(&signature) {
            return Due::Current;
        }
        match self.failed.get(&block) {
            Some(failed)
                if failed.signature == signature && !(failed.failure.transient() && retry) =>
            {
                Due::Waiting {
                    transient: failed.failure.transient(),
                }
            }
            _ => Due::Compute,
        }
    }

    /// Records a status computed with `signature`; answers the error this bookkeeping showed
    /// for it, which the status should no longer carry.
    pub(crate) fn computed(&mut self, block: Uuid, signature: Signature) -> Option<String> {
        self.computed.insert(block, signature);
        self.failed.remove(&block).and_then(|failed| failed.shown)
    }

    /// Records a status that failed with `signature`; answers the error to show in it once
    /// the failure is permanent or has repeated `SHOWN_AFTER` times.
    pub(crate) fn failed(
        &mut self,
        block: Uuid,
        signature: Signature,
        failure: Failure,
    ) -> Option<String> {
        self.computed.remove(&block);
        let (attempts, previous) = self
            .failed
            .get(&block)
            .map_or((0, None), |failed| (failed.attempts, failed.shown.clone()));
        let attempts = attempts.saturating_add(1);
        let shown = match !failure.transient() || attempts >= SHOWN_AFTER {
            true => Some(format!(
                "Could not read this block's versions: {}",
                failure.message
            )),
            false => previous,
        };
        self.failed.insert(
            block,
            Failed {
                signature,
                failure,
                attempts,
                shown: shown.clone(),
            },
        );
        shown
    }

    /// Forgets which statuses failed for want of the server, once it can be reached again,
    /// and which were computed: the new connection lists nothing until the graph lists what
    /// computing a status read again.
    pub(crate) fn reconnected(&mut self) {
        self.failed.retain(|_, failed| !failed.failure.transient());
        self.computed.clear();
    }

    /// Forgets which statuses failed for want of an object, once a block's head is
    /// announced: the object may be what was uploaded.
    pub(crate) fn announced(&mut self) {
        self.failed
            .retain(|_, failed| failed.failure.kind != FailureKind::Object);
    }

    /// Forgets the statuses of blocks no longer watched.
    fn keep_only(&mut self, watched: &HashSet<Uuid>) {
        self.computed.retain(|block, _| watched.contains(block));
        self.failed.retain(|block, _| watched.contains(block));
    }
}

/// What a watched block's status is computed from: the graph's revision, the revisions of
/// the block's and its repository's content, and the keyring's (`KeyBook::revision`), so a
/// read that failed for want of a key is tried again once keys arrive.
pub(crate) type Signature = (u64, u64, u64, u64);

struct Failed {
    signature: Signature,
    failure: Failure,
    attempts: u32,
    /// The message this failure put in the status's `error`, to clear once it computes.
    shown: Option<String>,
}

/// How many transient failures in a row a status takes before it shows the error.
const SHOWN_AFTER: u32 = 3;

/// Why a status could not be computed, and what could make trying again succeed.
#[derive(Clone, Debug)]
pub(crate) struct Failure {
    message: String,
    kind: FailureKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FailureKind {
    /// A request that broke off, timed out or found the server or the disk busy: nothing
    /// announces that it would now succeed, so it is tried again on the session's backoff.
    Transient,
    /// An object neither the store nor the server has yet: tried again when a block's head
    /// is announced (`Versions::announced`), which is how an upload of it arrives.
    Object,
    /// Anything else: a missing key (keys arriving move the signature), bytes that do not
    /// decode. Tried again only when its inputs change.
    Lasting,
}

impl Failure {
    pub(crate) fn client(error: ClientError) -> Self {
        let kind = match &error {
            error if error.is_unreachable() => FailureKind::Transient,
            ClientError::Unanswered
            | ClientError::Contended
            | ClientError::Refused(ErrorCode::Storage | ErrorCode::SlowDown, _) => {
                FailureKind::Transient
            }
            ClientError::Store(stored) => return Self::stored_as(stored, error.to_string()),
            ClientError::MissingObject(_) | ClientError::Refused(ErrorCode::ObjectNotFound, _) => {
                FailureKind::Object
            }
            _ => FailureKind::Lasting,
        };
        Self {
            message: error.to_string(),
            kind,
        }
    }

    fn stored(error: be_block_store::StoreError) -> Self {
        let message = error.to_string();
        Self::stored_as(&error, message)
    }

    fn stored_as(error: &be_block_store::StoreError, message: String) -> Self {
        let kind = match error {
            be_block_store::StoreError::Io(_) => FailureKind::Transient,
            be_block_store::StoreError::MissingObject(_) => FailureKind::Object,
            _ => FailureKind::Lasting,
        };
        Self { message, kind }
    }

    fn transient(&self) -> bool {
        self.kind == FailureKind::Transient
    }
}

impl From<Failure> for String {
    fn from(failure: Failure) -> String {
        failure.message
    }
}

struct Scanned {
    local: Uuid,
    real: Uuid,
    parent: Option<Uuid>,
    content_type: Uuid,
    metadata: BlockMetadata,
    head: Option<CommitId>,
    clean: bool,
}

#[derive(Default)]
struct Working {
    tree: Tree,
    real: HashMap<Uuid, Uuid>,
    heads: HashMap<Uuid, Option<CommitId>>,
}

/// The change a checkout shows, with all that was edited.
struct Snapshot {
    /// The checkout that shows it.
    state: Checkout,
    id: CommitId,
    commit: Commit,
    working: Working,
}

impl Snapshot {
    fn change(&self) -> ChangeId {
        self.commit.change_id(self.id)
    }

    fn description(&self) -> String {
        be_block_vcs::message_of(&self.commit)
            .unwrap_or_default()
            .to_owned()
    }

    fn parent(&self) -> Option<CommitId> {
        self.commit.parents.first().copied()
    }
}

/// The working change and the branch a step left a checkout on.
type Place = (Option<CommitId>, String);

struct Step {
    checkout: Option<Uuid>,
    action: Action,
    before: Place,
    after: Place,
}

pub(super) struct Context<'a> {
    pub(super) peer: &'a Arc<Peer<Store>>,
    pub(super) shared: &'a Arc<Mutex<Shared>>,
    pub(super) replicas: Reach<'a>,
}

fn failed(error: ClientError) -> String {
    error.to_string()
}

fn stored(error: be_block_store::StoreError) -> String {
    error.to_string()
}

/// Writes a watched block's status, made from its current one, telling its watchers when it
/// changed.
fn show_status(
    context: &Context<'_>,
    block: Uuid,
    status: impl FnOnce(&mut VersionStatus) -> VersionStatus,
) {
    let mut held = context
        .shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let entry = held.versions.entry(block).or_default();
    let mut current = entry.status.clone();
    let status = status(&mut current);
    if entry.status != status {
        entry.status = status;
        entry.revision += 1;
        held.touch(block);
    }
}

fn scope(checkout: Uuid) -> Scope {
    Scope {
        checkout,
        mask: scope_mask(checkout),
    }
}

fn stripped(metadata: &BlockMetadata) -> BlockMetadata {
    let mut metadata = metadata.clone();
    metadata.remove(&be_block_content::LOCAL_ID);
    // A snapshot keeps no thumbnail: each checkout's blocks draw their own.
    metadata.remove(&be_block_content::THUMBNAIL);
    metadata
}

fn tagged(metadata: &BlockMetadata, block: Uuid, local: Uuid) -> BlockMetadata {
    let mut metadata = metadata.clone();
    metadata.put(
        &be_block_content::LOCAL_ID,
        (block != local).then_some(&local),
    );
    metadata
}

fn attached(state: &Checkout) -> Result<Uuid, String> {
    state
        .repository
        .map(|repository| repository.0)
        .ok_or_else(|| "This checkout is not attached to a repository.".to_owned())
}

fn pick<T: Clone + PartialEq>(base: &T, ours: &T, theirs: &T) -> T {
    if ours == base {
        theirs.clone()
    } else {
        ours.clone()
    }
}

impl Versions {
    /// A `Versions` that reads and keeps trees and commits in `objects`.
    pub(super) fn sharing(objects: Objects) -> Self {
        Self {
            objects,
            ..Self::default()
        }
    }

    /// Runs `command`, once the blocks of the checkout it is for are written as the change shown,
    /// where a command before it was stopped. Without one, does just that.
    pub(super) async fn run(
        &mut self,
        context: &mut Context<'_>,
        block: Uuid,
        command: Option<VersionCommand>,
    ) -> Result<(), String> {
        refresh_heads(context).await?;
        if is_checkout(context, block) {
            self.write_out(context, block).await?;
        }
        let Some(command) = command else {
            return Ok(());
        };
        match command {
            VersionCommand::Adopt { block_id } => self.adopt(context, block, block_id).await,
            VersionCommand::Finish { description } => {
                let description = description.trim().to_owned();
                if description.is_empty() {
                    return Err("Say what this change does before saving it.".into());
                }
                answered(context, block).await?;
                self.finish(
                    context,
                    block,
                    &description,
                    Action::Finished {
                        description: description.clone(),
                    },
                )
                .await
            }
            VersionCommand::Update => self.update(context, block).await,
            VersionCommand::Switch { branch } => self.switch(context, block, &branch).await,
            VersionCommand::CreateBranch { name } => {
                self.create_branch(context, block, &name).await
            }
            VersionCommand::Discard { branch } => self.discard(context, block, &branch).await,
            VersionCommand::Merge { branch } => self.merge_branch(context, block, &branch).await,
            VersionCommand::NewCheckout { branch } => {
                self.new_checkout(context, block, &branch).await.map(|_| ())
            }
            VersionCommand::Resolve { block_id, take } => {
                self.resolve(context, block, block_id, take).await
            }
            VersionCommand::Undo { operation } => self.undo(context, block, operation).await,
            VersionCommand::Fork => self.fork(context, block).await.map(|_| ()),
            VersionCommand::PullUpstream => self.pull(context, block).await,
            VersionCommand::PushUpstream => self.push(context, block).await,
        }
    }

    async fn tree(
        &mut self,
        peer: &Peer<Store>,
        commit: Option<CommitId>,
    ) -> Result<Tree, Failure> {
        let Some(commit) = commit else {
            return Ok(Tree::default());
        };
        if let Some(tree) = self.objects.tree(commit) {
            return Ok(tree);
        }
        let manifest = self.commit_of(peer, commit).await?.manifest;
        #[cfg(test)]
        count_read("tree", commit);
        let stored = peer
            .read_manifest(&manifest)
            .await
            .map_err(Failure::client)?;
        let tree: Tree =
            be_wasm_schema::decode(&stored).map_err(|error| Failure::stored(error.into()))?;
        self.objects.put_tree(commit, tree.clone());
        Ok(tree)
    }

    /// The newest of `parents`, by time, which a commit made on them is never stamped before
    /// (`Peer::commit_time`).
    async fn newest_of(
        &mut self,
        peer: &Peer<Store>,
        parents: &[CommitId],
    ) -> Result<Option<Commit>, Failure> {
        let mut newest: Option<Commit> = None;
        for parent in parents {
            let commit = self.commit_of(peer, *parent).await?;
            if newest.as_ref().is_none_or(|held| held.time < commit.time) {
                newest = Some(commit);
            }
        }
        Ok(newest)
    }

    async fn commit_of(&mut self, peer: &Peer<Store>, commit: CommitId) -> Result<Commit, Failure> {
        if let Some(found) = self.objects.commit(commit) {
            return Ok(found);
        }
        let loaded = peer.load_reached(commit).await.map_err(Failure::client)?;
        #[cfg(test)]
        count_read("commit", commit);
        self.objects.put_commit(commit, loaded.clone());
        Ok(loaded)
    }

    async fn working(
        &mut self,
        context: &Context<'_>,
        checkout: Uuid,
        scanned: &[Scanned],
        saved: &Tree,
        root: Option<Uuid>,
    ) -> Result<Working, Failure> {
        let mut working = Working::default();
        working.tree.root = root;
        let scope = scope(checkout);
        for block in scanned {
            let (content, references) = match (block.clean, saved.entries.get(&block.local)) {
                (true, Some(entry)) => (entry.content.clone(), entry.references.clone()),
                _ => match block.head {
                    Some(head) => {
                        let commit = self.commit_of(context.peer, head).await?;
                        let listed = context
                            .peer
                            .references_of(block.real, &commit)
                            .await
                            .map_err(Failure::client)?;
                        let references = with_graph(context.shared, |graph| {
                            listed
                                .iter()
                                .map(|reference| graph.to_local(scope, *reference))
                                .collect()
                        });
                        (Some(commit.manifest), references)
                    }
                    None => (None, Vec::new()),
                },
            };
            working.real.insert(block.local, block.real);
            working.heads.insert(block.real, block.head);
            working.tree.entries.insert(
                block.local,
                Entry {
                    content_type: block.content_type,
                    parent: block.parent,
                    metadata: block.metadata.clone(),
                    content,
                    references,
                },
            );
        }
        working.tree.conflicts = saved
            .conflicts
            .iter()
            .filter(|(block, _)| working.tree.entries.contains_key(block))
            .map(|(block, conflict)| (*block, conflict.clone()))
            .collect();
        Ok(working)
    }

    async fn live(
        &mut self,
        context: &Context<'_>,
        checkout: Uuid,
        state: &Checkout,
    ) -> Result<(Tree, Working), Failure> {
        let saved = self.tree(context.peer, state.working()).await?;
        let scanned = with_graph(context.shared, |graph| scan(graph, checkout, state, &saved));
        let root = state.root.map(|root| {
            with_graph(context.shared, |graph| {
                graph.to_local(scope(checkout), root.0)
            })
        });
        let working = self
            .working(context, checkout, &scanned, &saved, root)
            .await?;
        Ok((saved, working))
    }

    async fn snapshot(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        state: &mut Checkout,
        repository: Uuid,
    ) -> Result<Snapshot, String> {
        if state.unwritten() {
            return Err(MOVED.into());
        }
        catch_up(context, checkout).await?;
        let (saved, working) = self.live(context, checkout, state).await?;
        if let Some(id) = state.working()
            && working.tree == saved
        {
            let commit = self.commit_of(context.peer, id).await?;
            let kept = self.without_twins(context, state, id).await?;
            if kept != *state {
                let let_go = |held: &mut Checkout| held.changes = kept.changes.clone();
                change_as_read(context, checkout, state, let_go).await?;
                *state = kept;
            }
            return Ok(Snapshot {
                state: state.clone(),
                id,
                commit,
                working,
            });
        }
        let (parents, identity, description) = match state.working() {
            Some(id) => {
                let commit = self.commit_of(context.peer, id).await?;
                let description = be_block_vcs::message_of(&commit)
                    .unwrap_or_default()
                    .to_owned();
                (commit.parents.clone(), commit.change_id(id), description)
            }
            None => (Vec::new(), ChangeId::new(), String::new()),
        };
        let id = self
            .write_snapshot(
                context,
                repository,
                &working.tree,
                &saved,
                parents,
                identity,
                &description,
            )
            .await?;
        let mut clean = with_graph(context.shared, |graph| left(graph, checkout, state));
        clean.extend(clean_heads(&working, &working.tree));
        let mut sealed = self.without_twins(context, state, id).await?;
        sealed.clean = clean.into_iter().collect();
        change_as_read(context, checkout, state, |held| {
            held.changes = sealed.changes.clone();
            held.clean = sealed.clean.clone();
        })
        .await?;
        *state = sealed;
        let commit = self.commit_of(context.peer, id).await?;
        Ok(Snapshot {
            state: state.clone(),
            id,
            commit,
            working,
        })
    }

    /// The changes `state` keeps, without those beside others (`apart`) that hold nothing `sealed`,
    /// the change shown, does not: what two devices sealed alike.
    async fn without_twins(
        &mut self,
        context: &Context<'_>,
        state: &Checkout,
        sealed: CommitId,
    ) -> Result<Checkout, String> {
        let mut kept = state.clone();
        kept.set_change(&state.branch, Some(sealed));
        let parents = self.commit_of(context.peer, sealed).await?.parents;
        for (name, twin) in state.changes.iter().filter(|(name, _)| is_apart(name)) {
            let alike = self.commit_of(context.peer, *twin).await?.parents == parents
                && self.tree(context.peer, Some(*twin)).await?
                    == self.tree(context.peer, Some(sealed)).await?;
            if *name != state.branch && (alike || self.is_empty(context.peer, *twin).await?) {
                kept.set_change(name, None);
            }
        }
        Ok(kept)
    }

    #[allow(clippy::too_many_arguments)]
    async fn write_snapshot(
        &mut self,
        context: &mut Context<'_>,
        repository: Uuid,
        tree: &Tree,
        known: &Tree,
        parents: Vec<CommitId>,
        change: ChangeId,
        description: &str,
    ) -> Result<CommitId, String> {
        let key = context.peer.sealing_key(repository).await.map_err(failed)?;
        let vault = context.peer.commits().vault();
        let manifest = tree.write(vault, key).map_err(stored)?;
        let newest = self.newest_of(context.peer, &parents).await?;
        let commit = be_block_vcs::snapshot(
            context.peer.commits(),
            key,
            manifest.clone(),
            parents,
            change,
            context.peer.account(),
            context.peer.commit_time(newest.as_ref()),
            description,
        )
        .map_err(stored)?;
        let mut held = vec![commit.hash()];
        held.extend(context.peer.objects_of(&manifest).await.map_err(failed)?);
        held.extend(tree_objects(context.peer, tree, known).await?);
        context
            .peer
            .hold(repository, &held, be_block_protocol::Hold::Lasting)
            .await
            .map_err(failed)?;
        self.objects.put_tree(commit, tree.clone());
        Ok(commit)
    }

    async fn put(
        &mut self,
        context: &mut Context<'_>,
        repository: Uuid,
        commit: Commit,
    ) -> Result<CommitId, String> {
        let key = context.peer.sealing_key(repository).await.map_err(failed)?;
        let id = context.peer.commits().put(key, &commit).map_err(stored)?;
        context
            .peer
            .hold(repository, &[id.hash()], be_block_protocol::Hold::Lasting)
            .await
            .map_err(failed)?;
        self.objects.put_commit(id, commit);
        Ok(id)
    }

    async fn start_change(
        &mut self,
        context: &mut Context<'_>,
        repository: Uuid,
        parent: CommitId,
    ) -> Result<CommitId, String> {
        let held = self.commit_of(context.peer, parent).await?;
        let time = context.peer.commit_time(Some(&held));
        let commit = Commit::new(held.manifest, context.peer.account(), time)
            .with_parents(vec![parent])
            .with_change(ChangeId::new())
            .with_kind(CommitKind::Snapshot(String::new()));
        let id = self.put(context, repository, commit).await?;
        if let Some(tree) = self.objects.tree(parent) {
            self.objects.put_tree(id, tree);
        }
        Ok(id)
    }

    async fn merged(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        base: &Tree,
        ours: &Tree,
        theirs: &Tree,
    ) -> Result<Tree, String> {
        let mut plan = be_block_vcs::merge(base, ours, theirs);
        for merge in std::mem::take(&mut plan.contents) {
            let (manifest, references, derived, conflicted) =
                merge_content(context, checkout, &merge).await?;
            if let Some(entry) = plan.tree.entries.get_mut(&merge.block) {
                entry.content = manifest;
                entry.references = references;
                if let Some(derived) = derived {
                    entry.metadata.derived = derived;
                }
            }
            if conflicted {
                plan.tree.conflicts.insert(
                    merge.block,
                    be_block_vcs::Conflict::between(
                        ConflictKind::Content,
                        merge.block,
                        base,
                        ours,
                        theirs,
                    ),
                );
            }
        }
        Ok(plan.tree)
    }

    /// Has `checkout`, whose blocks read as `from`, show the change `to` of `branch`. Its blocks
    /// are written after (`write_out`): one stopped meanwhile finds here what is left to do.
    async fn turn(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        from: &Snapshot,
        to: CommitId,
        branch: &str,
    ) -> Result<(), String> {
        // Offline it may not be on this device: that is found out while nothing has changed.
        let tree = self.tree(context.peer, Some(to)).await?;
        let offline = !context.peer.is_attached();
        for (block, entry) in tree.entries.iter().filter(|_| offline) {
            let shown = from.working.tree.entries.get(block);
            if let Some(content) = &entry.content
                && shown.and_then(|shown| shown.content.as_ref()) != Some(content)
            {
                let read = context.peer.read_manifest(content).await;
                read.map_err(failed)?;
            }
        }
        let mut clean = with_graph(context.shared, |graph| left(graph, checkout, &from.state));
        clean.extend(clean_heads(&from.working, &from.working.tree));
        let written = Written {
            turn: Uuid::now_v7(),
            over: vec![from.id],
        };
        change_as_read(context, checkout, &from.state, |held| {
            held.set_change(branch, Some(to));
            held.branch = branch.to_owned();
            held.clean = clean.clone().into_iter().collect();
            held.written = written.clone();
        })
        .await
    }

    /// Writes the blocks of `checkout` as the change it shows, where they are still to be, and
    /// lists what was edited elsewhere in one that a move took out of it.
    async fn write_out(&mut self, context: &mut Context<'_>, checkout: Uuid) -> Result<(), String> {
        let state = read::<Checkout>(context.peer, checkout).await?.0;
        let (written, Some(to)) = (&state.written, state.working()) else {
            return Ok(());
        };
        if !state.unwritten() {
            let strays = with_graph(context.shared, |graph| strays(graph, checkout, &state));
            for (block, _) in strays {
                // The head the graph has may be an older one than that.
                if edited(context, &state, block, Vec::new()).await? {
                    keep(context, state.root.map_or(checkout, |root| root.0), block).await?;
                }
            }
            return Ok(());
        }
        let tree = self.tree(context.peer, Some(to)).await?;
        let mut over = Vec::new();
        for change in &written.over {
            over.push(self.tree(context.peer, Some(*change)).await?);
        }
        let wrote = async {
            let wrote = write_blocks(context, checkout, &state, &tree, &over).await?;
            let Some((heads, real)) = wrote else {
                return Ok(None);
            };
            let from = match written.over.contains(&to) {
                true => &tree,
                false => over.first().unwrap_or(&tree),
            };
            let shown = (to, &tree);
            let conflicts = conflict_views(context, checkout, &state, from, shown, &real).await?;
            let root = tree.root.and_then(|root| real.get(&root).copied());
            let mut clean = with_graph(context.shared, |graph| left(graph, checkout, &state));
            clean.extend(heads);
            Ok(Some((clean, root.map(BlockRef), conflicts)))
        }
        .await;
        let marked = change::<Checkout>(context, checkout, |held| {
            // Another device has it show another change by now, which the blocks may read as this
            // one over: they are to be written once more.
            if held.written.turn != state.written.turn {
                let reads_so = held.unwritten() || held.working() != Some(to);
                if reads_so && !held.written.over.contains(&to) {
                    held.written.over.push(to);
                }
                return Ok(());
            }
            let Ok(Some((clean, root, conflicts))) = &wrote else {
                return Ok(());
            };
            if held.written != state.written || held.working() != Some(to) {
                return Ok(());
            }
            held.clean = clean.clone().into_iter().collect();
            held.root = root.or(held.root);
            held.conflicts = conflicts.iter().cloned().collect();
            held.written.over.clear();
            Ok(())
        })
        .await;
        wrote.and(marked)
    }

    /// Has `checkout` show the change `to`, and keeps that as `step`.
    async fn step_to(
        &mut self,
        context: &mut Context<'_>,
        (checkout, repository): (Uuid, Uuid),
        from: &Snapshot,
        to: CommitId,
        step: Step,
    ) -> Result<(), String> {
        let branch = step.after.1.clone();
        self.turn(context, checkout, from, to, &branch).await?;
        let kept = self.operate(context, repository, step, |_| Ok(())).await;
        self.write_out(context, checkout).await?;
        kept
    }

    async fn operate(
        &mut self,
        context: &mut Context<'_>,
        repository: Uuid,
        step: Step,
        edit: impl Fn(&mut Repository) -> Result<(), String>,
    ) -> Result<(), String> {
        let (id, time, author) = (Uuid::now_v7(), now_milliseconds(), context.peer.account());
        change::<Repository>(context, repository, |held| {
            let branches = (*held.branches).clone();
            edit(held)?;
            held.record(Operation {
                id,
                time,
                author,
                action: step.action.clone(),
                checkout: step.checkout,
                before: View {
                    branches,
                    working: step.before.0,
                    branch: step.before.1.clone(),
                },
                after: View {
                    branches: (*held.branches).clone(),
                    working: step.after.0,
                    branch: step.after.1.clone(),
                },
            });
            Ok(())
        })
        .await
    }

    async fn finish(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        description: &str,
        action: Action,
    ) -> Result<(), String> {
        let mut state = read::<Checkout>(context.peer, checkout).await?.0;
        let repository = attached(&state)?;
        let current = self
            .snapshot(context, checkout, &mut state, repository)
            .await?;
        let parent = current.parent();
        let head = read::<Repository>(context.peer, repository)
            .await?
            .0
            .branch(&state.branch);
        if head.is_none() && is_apart(&state.branch) {
            return Err("This change is on no branch. Make one for it first.".into());
        }
        // One whose branch is gone makes it again.
        if head.is_some() && head != parent {
            return Err(format!(
                "Newer changes arrived on {}. Bring them in first.",
                state.branch
            ));
        }
        if self.is_empty(context.peer, current.id).await? {
            return Err("Nothing has changed yet.".into());
        }
        let newest = self
            .newest_of(context.peer, &current.commit.parents)
            .await?;
        let finished = Commit::new(
            current.commit.manifest.clone(),
            context.peer.account(),
            context.peer.commit_time(newest.as_ref()),
        )
        .with_parents(current.commit.parents.clone())
        .with_change(current.change())
        .with_kind(CommitKind::Snapshot(description.to_owned()));
        let finished = self.put(context, repository, finished).await?;
        self.objects
            .put_tree(finished, current.working.tree.clone());
        let next = self.start_change(context, repository, finished).await?;
        let branch = state.branch.clone();
        self.operate(
            context,
            repository,
            Step {
                checkout: Some(checkout),
                action,
                before: (Some(current.id), branch.clone()),
                after: (Some(next), branch.clone()),
            },
            |held| {
                if held.branch(&branch) != head {
                    return Err(format!(
                        "Newer changes arrived on {branch} while saving. Bring them in first."
                    ));
                }
                *held = held.with_branch(&branch, Some(finished));
                Ok(())
            },
        )
        .await?;
        change::<Checkout>(context, checkout, |held| {
            // What another device made of it meanwhile stays.
            if held.change(&branch) == Some(current.id) {
                held.set_change(&branch, Some(next));
            }
            Ok(())
        })
        .await
    }

    /// Whether the working change `id` holds nothing its branch's version does not.
    async fn is_empty(&mut self, peer: &Peer<Store>, id: CommitId) -> Result<bool, Failure> {
        match self.commit_of(peer, id).await?.parents[..] {
            [parent] => {
                Ok(self.tree(peer, Some(parent)).await? == self.tree(peer, Some(id)).await?)
            }
            _ => Ok(false),
        }
    }

    async fn adopt(
        &mut self,
        context: &mut Context<'_>,
        repository: Uuid,
        root: Uuid,
    ) -> Result<(), String> {
        let held = read::<Repository>(context.peer, repository).await?.0;
        if !held.branches.is_empty() {
            return Err("This repository already has history.".into());
        }
        let Some(node) = with_graph(context.shared, |graph| graph.get(root).cloned()) else {
            return Err("That block is not in this organization.".into());
        };
        if node.content_type == Checkout::CONTENT_TYPE
            || node.content_type == Repository::CONTENT_TYPE
        {
            return Err("A repository or a checkout cannot be versioned itself.".into());
        }
        if with_graph(context.shared, |graph| graph.scope_of(root)).is_some() {
            return Err("That block is already inside a checkout.".into());
        }
        let checkout = Uuid::now_v7();
        let name = node
            .metadata
            .name()
            .map_or_else(|| "Checkout".to_owned(), |name| format!("{name} checkout"));
        let parent = node.parent.ok_or_else(unplaced)?;
        let listing = be_block_content::ChildChange::Replace {
            old: root,
            new: checkout,
        };
        takes(context, parent, listing).await?;
        create(
            context,
            checkout,
            Checkout::CONTENT_TYPE,
            parent,
            BlockMetadata::named(name),
        )
        .await?;
        let state = Checkout {
            repository: Some(BlockRef(repository)),
            branch: MAIN_BRANCH.to_owned(),
            root: Some(BlockRef(root)),
            ..Checkout::default()
        };
        save_new(context, checkout, &state).await?;
        set_parent(context, root, BlockParent::Block(checkout)).await?;
        relist(context, parent, listing).await?;
        self.finish(
            context,
            checkout,
            "Started keeping versions",
            Action::StartedVersioning,
        )
        .await
    }

    async fn new_checkout(
        &mut self,
        context: &mut Context<'_>,
        repository: Uuid,
        branch: &str,
    ) -> Result<Uuid, String> {
        let held = read::<Repository>(context.peer, repository).await?.0;
        let head = held
            .branch(branch)
            .ok_or_else(|| format!("There is no branch named {branch}."))?;
        let tree = self.tree(context.peer, Some(head)).await?;
        let parent = with_graph(context.shared, |graph| {
            graph.get(repository).and_then(|node| node.parent)
        })
        .unwrap_or(BlockParent::Root);
        let checkout = Uuid::now_v7();
        let listing = be_block_content::ChildChange::Add(checkout);
        takes(context, parent, listing).await?;
        create(
            context,
            checkout,
            Checkout::CONTENT_TYPE,
            parent,
            BlockMetadata::named(format!("{branch} checkout")),
        )
        .await?;
        let state = Checkout::default();
        let wrote = write_blocks(context, checkout, &state, &tree, &[]).await?;
        let (heads, real) = wrote.ok_or("Something else changed the new checkout.")?;
        let working = self.start_change(context, repository, head).await?;
        let state = Checkout {
            repository: Some(BlockRef(repository)),
            branch: branch.to_owned(),
            changes: [(branch.to_owned(), working)].into_iter().collect(),
            root: tree
                .root
                .and_then(|root| real.get(&root).copied().map(BlockRef)),
            clean: heads.into_iter().collect(),
            ..Checkout::default()
        };
        save_new(context, checkout, &state).await?;
        relist(context, parent, listing).await?;
        self.operate(
            context,
            repository,
            Step {
                checkout: Some(checkout),
                action: Action::NewCheckout {
                    branch: branch.to_owned(),
                },
                before: (None, String::new()),
                after: (Some(working), branch.to_owned()),
            },
            |_| Ok(()),
        )
        .await?;
        Ok(checkout)
    }

    /// Brings what the shown branch gained since into its working change.
    async fn update(&mut self, context: &mut Context<'_>, checkout: Uuid) -> Result<(), String> {
        let mut state = read::<Checkout>(context.peer, checkout).await?.0;
        let repository = attached(&state)?;
        let branch = state.branch.clone();
        let onto = read::<Repository>(context.peer, repository)
            .await?
            .0
            .branch(&branch)
            .ok_or("The branch this checkout follows is gone.")?;
        let current = self
            .snapshot(context, checkout, &mut state, repository)
            .await?;
        let parent = current.parent();
        if parent == Some(onto) {
            return Ok(());
        }
        let base = self.tree(context.peer, parent).await?;
        let theirs = self.tree(context.peer, Some(onto)).await?;
        let tree = self
            .merged(context, checkout, &base, &current.working.tree, &theirs)
            .await?;
        let mut parents = current.commit.parents.clone();
        match parents.first_mut() {
            Some(first) => *first = onto,
            None => parents.push(onto),
        }
        parents.dedup();
        let id = self
            .write_snapshot(
                context,
                repository,
                &tree,
                &current.working.tree,
                parents,
                current.change(),
                &current.description(),
            )
            .await?;
        let step = Step {
            checkout: Some(checkout),
            action: Action::BroughtIn {
                branch: branch.clone(),
            },
            before: (Some(current.id), branch.clone()),
            after: (Some(id), branch),
        };
        self.step_to(context, (checkout, repository), &current, id, step)
            .await
    }

    async fn switch(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        branch: &str,
    ) -> Result<(), String> {
        let state = read::<Checkout>(context.peer, checkout).await?.0;
        if state.branch == branch {
            return Ok(());
        }
        let repository = attached(&state)?;
        let (from, to) = self.go_to(context, checkout, state, branch).await?;
        let step = Step {
            checkout: Some(checkout),
            action: Action::Switched {
                branch: branch.to_owned(),
            },
            before: (Some(from.id), from.state.branch.clone()),
            after: (Some(to), branch.to_owned()),
        };
        self.step_to(context, (checkout, repository), &from, to, step)
            .await
    }

    /// What is shown on `branch` once `checkout` moves there: its working change as it was left
    /// here, or, where that holds nothing and newer versions came, a new one on the newest. What
    /// was edited is sealed on the branch shown until now, which is answered first.
    async fn go_to(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        mut state: Checkout,
        branch: &str,
    ) -> Result<(Snapshot, CommitId), String> {
        answered(context, checkout).await?;
        let repository = attached(&state)?;
        let from = self
            .snapshot(context, checkout, &mut state, repository)
            .await?;
        let held = read::<Repository>(context.peer, repository).await?.0;
        let head = held.branch(branch);
        let mut to = state.change(branch);
        if let (Some(change), Some(head)) = (to, head)
            && self.commit_of(context.peer, change).await?.parents != [head]
            && self.is_empty(context.peer, change).await?
        {
            to = None;
        }
        let to = match (to, head) {
            (Some(change), _) => change,
            (None, Some(head)) => self.start_change(context, repository, head).await?,
            (None, None) => return Err(format!("There is no branch named {branch}.")),
        };
        Ok((from, to))
    }

    /// Lets go of what was changed on `branch`, which is gone or never was one, and is not shown.
    async fn discard(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        branch: &str,
    ) -> Result<(), String> {
        let state = read::<Checkout>(context.peer, checkout).await?.0;
        let repository = attached(&state)?;
        let held = read::<Repository>(context.peer, repository).await?.0;
        if held.branch(branch).is_some() || state.branch == branch {
            return Err(format!("{branch} is still a branch in use."));
        }
        let change = state
            .change(branch)
            .ok_or_else(|| format!("There is nothing left on {branch}."))?;
        let step = Step {
            checkout: Some(checkout),
            action: Action::Discarded {
                branch: branch.to_owned(),
            },
            before: (Some(change), branch.to_owned()),
            after: (None, branch.to_owned()),
        };
        self.operate(context, repository, step, |_| Ok(())).await?;
        put_change(context, (checkout, &held), branch, (Some(change), None)).await
    }

    async fn merge_branch(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        branch: &str,
    ) -> Result<(), String> {
        let mut state = read::<Checkout>(context.peer, checkout).await?.0;
        let repository = attached(&state)?;
        if branch == state.branch {
            return Err(format!("This checkout is already on {branch}."));
        }
        let other = read::<Repository>(context.peer, repository)
            .await?
            .0
            .branch(branch)
            .ok_or_else(|| format!("There is no branch named {branch}."))?;
        let current = self
            .snapshot(context, checkout, &mut state, repository)
            .await?;
        let parent = current.parent();
        context.peer.fetch_history(other).await.map_err(failed)?;
        let ancestor = match parent {
            Some(parent) => {
                context.peer.fetch_history(parent).await.map_err(failed)?;
                let commits = context.peer.commits();
                if current.commit.parents.contains(&other)
                    || commits.is_ancestor(other, parent).map_err(stored)? == Descent::Yes
                {
                    return Err(format!("Everything on {branch} is already here."));
                }
                match commits
                    .common_ancestor(parent, other, None)
                    .map_err(stored)?
                {
                    MergeBase::Behind => {
                        return Err(format!("Everything on {branch} is already here."));
                    }
                    MergeBase::Base(base) => Some(base),
                    // A repository's snapshots are of no session's order.
                    MergeBase::Replayed { on, .. } => on,
                    // Past history thinned away, the snapshot this checkout is on, as a merge
                    // base walk falls back.
                    MergeBase::Unreached => Some(parent),
                    MergeBase::Unrelated => None,
                }
            }
            None => None,
        };
        let base = self.tree(context.peer, ancestor).await?;
        let theirs = self.tree(context.peer, Some(other)).await?;
        let tree = self
            .merged(context, checkout, &base, &current.working.tree, &theirs)
            .await?;
        let mut parents = current.commit.parents.clone();
        parents.push(other);
        let id = self
            .write_snapshot(
                context,
                repository,
                &tree,
                &current.working.tree,
                parents,
                current.change(),
                &current.description(),
            )
            .await?;
        let on = state.branch.clone();
        let step = Step {
            checkout: Some(checkout),
            action: Action::Merged {
                branch: branch.to_owned(),
            },
            before: (Some(current.id), on.clone()),
            after: (Some(id), on),
        };
        self.step_to(context, (checkout, repository), &current, id, step)
            .await
    }

    async fn create_branch(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        name: &str,
    ) -> Result<(), String> {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Err("A branch needs a name.".into());
        }
        if is_apart(&name) {
            return Err(format!("{name} is no name for a branch. Choose another."));
        }
        let state = read::<Checkout>(context.peer, checkout).await?.0;
        let repository = attached(&state)?;
        let working = state
            .working()
            .ok_or("Save a change before making a branch.")?;
        if let Some(change) = state.change(&name)
            && !self.is_empty(context.peer, change).await?
        {
            return Err(format!("There is already a branch named {name}."));
        }
        let base = self
            .commit_of(context.peer, working)
            .await?
            .parents
            .first()
            .copied()
            .ok_or("Save a change before making a branch.")?;
        self.operate(
            context,
            repository,
            Step {
                checkout: Some(checkout),
                action: Action::MadeBranch { name: name.clone() },
                before: (Some(working), state.branch.clone()),
                after: (Some(working), name.clone()),
            },
            |held| {
                if held.branch(&name).is_some() {
                    return Err(format!("There is already a branch named {name}."));
                }
                *held = held.with_branch(&name, Some(base));
                Ok(())
            },
        )
        .await?;
        let put = |held: &mut Checkout| held.move_change(&state.branch, &name);
        change_as_read(context, checkout, &state, put).await
    }

    async fn resolve(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        block: Uuid,
        take: ConflictSide,
    ) -> Result<(), String> {
        let mut state = read::<Checkout>(context.peer, checkout).await?.0;
        let repository = attached(&state)?;
        let current = self
            .snapshot(context, checkout, &mut state, repository)
            .await?;
        let local = with_graph(context.shared, |graph| {
            graph.to_local(scope(checkout), block)
        });
        let mut tree = current.working.tree.clone();
        let name = tree
            .entries
            .get(&local)
            .and_then(|entry| entry.metadata.name())
            .unwrap_or_else(|| "Untitled".to_owned());
        let (side, kept) = match take {
            ConflictSide::Base => (Some(Side::Base), Kept::Base),
            ConflictSide::Ours => (Some(Side::Ours), Kept::Ours),
            ConflictSide::Theirs => (Some(Side::Theirs), Kept::Theirs),
            ConflictSide::Merged => (None, Kept::AsItIs),
        };
        if !tree.resolve(local, side) {
            return Err("That conflict is already sorted out.".into());
        }
        let id = self
            .write_snapshot(
                context,
                repository,
                &tree,
                &current.working.tree,
                current.commit.parents.clone(),
                current.change(),
                &current.description(),
            )
            .await?;
        let branch = state.branch.clone();
        let step = Step {
            checkout: Some(checkout),
            action: Action::Resolved { name, kept },
            before: (Some(current.id), branch.clone()),
            after: (Some(id), branch),
        };
        self.step_to(context, (checkout, repository), &current, id, step)
            .await
    }

    async fn undo(
        &mut self,
        context: &mut Context<'_>,
        block: Uuid,
        operation: Uuid,
    ) -> Result<(), String> {
        let repository = match is_checkout(context, block) {
            true => attached(&read::<Checkout>(context.peer, block).await?.0)?,
            false => block,
        };
        let target = read::<Repository>(context.peer, repository)
            .await?
            .0
            .operation(operation)
            .cloned()
            .ok_or("That step is no longer in the history.")?;
        let mut step = Step {
            checkout: None,
            action: Action::Undid {
                operation,
                what: target.action.describe(),
            },
            before: (None, String::new()),
            after: (None, String::new()),
        };
        if let Some(checkout) = target.checkout
            && target.before != target.after
            && (target.before.working != target.after.working
                || target.before.branch != target.after.branch)
        {
            // It may be another than the one the command is for.
            self.write_out(context, checkout).await?;
            let (was, is) = (&target.before, &target.after);
            let went = match (was.working, is.working) {
                (None, _) if was.branch.is_empty() => {
                    set_parent(context, checkout, BlockParent::Detached).await?;
                    None
                }
                // It threw a change away, or took that back.
                (None, _) | (_, None) => {
                    let held = read::<Repository>(context.peer, repository).await?.0;
                    let changed = (is.working, was.working);
                    put_change(context, (checkout, &held), &was.branch, changed).await?;
                    let place = |view: &View| (view.working, view.branch.clone());
                    Some((place(is), place(was)))
                }
                (Some(_), Some(_)) if was.branch == is.branch => {
                    self.revert(context, checkout, repository, &target).await?
                }
                // It made or removed a branch, and took the change along.
                (working, _) if working == is.working => {
                    self.move_back(context, checkout, repository, &target)
                        .await?
                }
                (Some(_), Some(_)) => {
                    let state = read::<Checkout>(context.peer, checkout).await?.0;
                    match state.branch == was.branch {
                        true => None,
                        false => {
                            let (from, to) =
                                self.go_to(context, checkout, state, &was.branch).await?;
                            self.turn(context, checkout, &from, to, &was.branch).await?;
                            let branch = was.branch.clone();
                            Some(((Some(from.id), from.state.branch), (Some(to), branch)))
                        }
                    }
                }
            };
            if let Some((before, after)) = went {
                step.checkout = Some(checkout);
                step.before = before;
                step.after = after;
            }
        }
        let names: BTreeSet<&String> = target
            .before
            .branches
            .keys()
            .chain(target.after.branches.keys())
            .collect();
        let moved: Vec<(String, Option<CommitId>, Option<CommitId>)> = names
            .into_iter()
            .filter_map(|name| {
                let before = target.before.branches.get(name).copied();
                let after = target.after.branches.get(name).copied();
                (before != after).then(|| (name.clone(), before, after))
            })
            .collect();
        let skipped = RefCell::new(Vec::new());
        self.operate(context, repository, step, |held| {
            skipped.borrow_mut().clear();
            for (name, before, after) in &moved {
                if held.branch(name) == *after {
                    *held = held.with_branch(name, *before);
                } else {
                    skipped.borrow_mut().push(name.clone());
                }
            }
            Ok(())
        })
        .await?;
        if let Some(checkout) = target.checkout {
            self.write_out(context, checkout).await?;
        }
        let skipped = skipped.into_inner();
        match skipped.is_empty() {
            true => Ok(()),
            false => Err(format!(
                "These branches moved on since, and were left alone: {}.",
                skipped.join(", ")
            )),
        }
    }

    /// Undoes what `target` did to a working change, on the branch the change is on now, which
    /// need not be the one shown. None where the change is gone.
    async fn revert(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        repository: Uuid,
        target: &Operation,
    ) -> Result<Option<(Place, Place)>, String> {
        let (before, after) = (&target.before, &target.after);
        let (Some(then_id), Some(later_id)) = (before.working, after.working) else {
            return Err("That step cannot be undone.".into());
        };
        let then = self.commit_of(context.peer, then_id).await?;
        let later = self.commit_of(context.peer, later_id).await?;
        let mut state = read::<Checkout>(context.peer, checkout).await?.0;
        // Where it was made, or else wherever it was taken since.
        let mut on = after.branch.clone();
        let holds = state
            .changes
            .iter()
            .map(|(branch, change)| (branch.clone(), *change));
        let made_on = state.change(&on).map(|change| (on.clone(), change));
        for (branch, change) in made_on.into_iter().chain(holds.collect::<Vec<_>>()) {
            let held = self.commit_of(context.peer, change).await?;
            if held.change_id(change) == later.change_id(later_id) {
                on = branch;
                break;
            }
        }
        let shown = on == state.branch;
        let current = match (shown, state.change(&on)) {
            (true, _) => {
                self.snapshot(context, checkout, &mut state, repository)
                    .await?
            }
            (false, Some(id)) => Snapshot {
                id,
                state: state.clone(),
                commit: self.commit_of(context.peer, id).await?,
                working: Working {
                    tree: self.tree(context.peer, Some(id)).await?,
                    ..Working::default()
                },
            },
            (false, None) => return Ok(None),
        };
        let restored = self.tree(context.peer, Some(then_id)).await?;
        let id = if current.id == later_id {
            then_id
        } else {
            let undone = self.tree(context.peer, Some(later_id)).await?;
            let tree = self
                .merged(context, checkout, &undone, &current.working.tree, &restored)
                .await?;
            let described = |commit: &Commit| {
                be_block_vcs::message_of(commit)
                    .unwrap_or_default()
                    .to_owned()
            };
            self.write_snapshot(
                context,
                repository,
                &tree,
                &current.working.tree,
                pick(&later.parents, &current.commit.parents, &then.parents),
                pick(
                    &later.change_id(later_id),
                    &current.change(),
                    &then.change_id(then_id),
                ),
                &pick(
                    &described(&later),
                    &current.description(),
                    &described(&then),
                ),
            )
            .await?
        };
        match shown {
            true => {
                self.turn(context, checkout, &current, id, &on).await?;
            }
            false => {
                let put = |held: &mut Checkout| held.set_change(&on, Some(id));
                change_as_read(context, checkout, &state, put).await?;
            }
        }
        Ok(Some(((Some(current.id), on.clone()), (Some(id), on))))
    }

    /// Takes the change `target` moved from one branch to another back. It stays where the
    /// first has a change of its own by now, or either branch has moved.
    async fn move_back(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        repository: Uuid,
        target: &Operation,
    ) -> Result<Option<(Place, Place)>, String> {
        let (to, from) = (&target.before.branch, &target.after.branch);
        let held = read::<Repository>(context.peer, repository).await?.0;
        let mut state = read::<Checkout>(context.peer, checkout).await?.0;
        // What was typed since the last step counts as a change too.
        let current = self
            .snapshot(context, checkout, &mut state, repository)
            .await?;
        let taken = match state.change(to) {
            Some(change) => !self.is_empty(context.peer, change).await?,
            None => false,
        };
        let moved = [to, from].into_iter().any(|name| {
            let (before, after) = (&target.before.branches, &target.after.branches);
            before.get(name) != after.get(name) && held.branch(name) != after.get(name).copied()
        });
        let Some(change) = state.change(from).filter(|_| !taken && !moved) else {
            return Ok(None);
        };
        if state.branch == *to {
            self.turn(context, checkout, &current, change, to).await?;
        }
        let state = read::<Checkout>(context.peer, checkout).await?.0;
        let put = |held: &mut Checkout| held.move_change(from, to);
        change_as_read(context, checkout, &state, put).await?;
        Ok(Some((
            (Some(change), from.clone()),
            (Some(change), to.clone()),
        )))
    }

    async fn fork(&mut self, context: &mut Context<'_>, repository: Uuid) -> Result<Uuid, String> {
        let held = read::<Repository>(context.peer, repository).await?.0;
        let node = with_graph(context.shared, |graph| graph.get(repository).cloned())
            .ok_or("That repository is not in this organization.")?;
        let parent = node.parent.ok_or_else(unplaced)?;
        let fork = Uuid::now_v7();
        let listing = be_block_content::ChildChange::Add(fork);
        takes(context, parent, listing).await?;
        let heads: Vec<CommitId> = held.branches.values().copied().collect();
        let objects = self
            .reachable(context.peer, &heads, &HashSet::new())
            .await?;
        let name = node
            .metadata
            .name()
            .map_or_else(|| "Fork".to_owned(), |name| format!("{name} fork"));
        create(
            context,
            fork,
            Repository::CONTENT_TYPE,
            parent,
            BlockMetadata::named(name),
        )
        .await?;
        context
            .peer
            .hold(fork, &objects, be_block_protocol::Hold::Lasting)
            .await
            .map_err(failed)?;
        let state = Repository {
            branches: held
                .branches
                .iter()
                .map(|(name, head)| (name.clone(), *head))
                .collect(),
            upstream: Some(BlockRef(repository)),
            ..Repository::default()
        };
        save_new(context, fork, &state).await?;
        relist(context, parent, listing).await?;
        Ok(fork)
    }

    async fn pull(&mut self, context: &mut Context<'_>, repository: Uuid) -> Result<(), String> {
        let held = read::<Repository>(context.peer, repository).await?.0;
        let BlockRef(upstream) = held.upstream.ok_or("This repository has no upstream.")?;
        let theirs = read::<Repository>(context.peer, upstream).await?.0;
        self.carry(context, &theirs, repository, Action::Pulled)
            .await
    }

    async fn push(&mut self, context: &mut Context<'_>, repository: Uuid) -> Result<(), String> {
        let held = read::<Repository>(context.peer, repository).await?.0;
        let BlockRef(upstream) = held.upstream.ok_or("This repository has no upstream.")?;
        self.carry(context, &held, upstream, Action::Pushed).await
    }

    async fn carry(
        &mut self,
        context: &mut Context<'_>,
        from: &Repository,
        into: Uuid,
        action: Action,
    ) -> Result<(), String> {
        let current = read::<Repository>(context.peer, into).await?.0;
        let mut known = HashSet::new();
        for head in current.branches.values() {
            context.peer.fetch_history(*head).await.map_err(failed)?;
            known.extend(context.peer.commits().ancestry(*head).map_err(stored)?);
        }
        let mut moved = Vec::new();
        let mut diverged = Vec::new();
        for (name, head) in from.branches.iter() {
            context.peer.fetch_history(*head).await.map_err(failed)?;
            match current.branch(name) {
                Some(existing) if existing == *head => {}
                Some(existing)
                    if context
                        .peer
                        .commits()
                        .is_ancestor(existing, *head)
                        .map_err(stored)?
                        != Descent::Yes =>
                {
                    diverged.push(name.clone());
                }
                existing => moved.push((name.clone(), existing, *head)),
            }
        }
        let heads: Vec<CommitId> = moved.iter().map(|(_, _, head)| *head).collect();
        let objects = self.reachable(context.peer, &heads, &known).await?;
        context
            .peer
            .hold(into, &objects, be_block_protocol::Hold::Lasting)
            .await
            .map_err(failed)?;
        if !moved.is_empty() {
            let step = Step {
                checkout: None,
                action,
                before: (None, String::new()),
                after: (None, String::new()),
            };
            self.operate(context, into, step, |repository| {
                for (name, expected, head) in &moved {
                    if repository.branch(name) == *expected {
                        *repository = repository.with_branch(name, Some(*head));
                    }
                }
                Ok(())
            })
            .await?;
        }
        match diverged.is_empty() {
            true => Ok(()),
            false => Err(format!(
                "These branches have diverged and were left alone: {}.",
                diverged.join(", ")
            )),
        }
    }

    async fn reachable(
        &mut self,
        peer: &Peer<Store>,
        heads: &[CommitId],
        known: &HashSet<CommitId>,
    ) -> Result<Vec<Hash>, String> {
        let mut objects = Vec::new();
        let mut seen = HashSet::new();
        let mut frontier: Vec<CommitId> = heads.to_vec();
        while let Some(commit) = frontier.pop() {
            if known.contains(&commit) || !seen.insert(commit) {
                continue;
            }
            let loaded = self.commit_of(peer, commit).await?;
            objects.push(commit.hash());
            objects.extend(peer.objects_of(&loaded.manifest).await.map_err(failed)?);
            let tree = self.tree(peer, Some(commit)).await?;
            objects.extend(tree_objects(peer, &tree, &Tree::default()).await?);
            frontier.extend(loaded.parents);
        }
        objects.sort_unstable();
        objects.dedup();
        Ok(objects)
    }

    pub(super) fn watch(shared: &Arc<Mutex<Shared>>, block: Uuid) {
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .version_watch
            .insert(block);
    }

    /// Stops computing a block's status. The loop refreshes the statuses each round, so the
    /// round that runs this command lets go of what the status read (`refresh`).
    pub(super) fn unwatch(shared: &Arc<Mutex<Shared>>, block: Uuid) {
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .version_watch
            .remove(&block);
    }

    /// Lists the subtrees of the followed checkouts' roots and the blocks they read, and lets
    /// go of the rest.
    fn reconcile(&mut self, context: &Context<'_>) {
        let followed = &self.followed;
        self.unsaved
            .retain(|id, _| followed.values().any(|held| held.changes.contains(id)));
        let roots: BTreeSet<Uuid> = self
            .followed
            .values()
            .filter_map(|followed| followed.root)
            .collect();
        let blocks: BTreeSet<Uuid> = self
            .followed
            .values()
            .flat_map(|followed| followed.blocks.iter().copied())
            .collect();
        let listed = (roots, blocks);
        if listed != self.listed {
            let queries = listed
                .0
                .iter()
                .map(|root| Query::Subtree(*root))
                .chain(listed.1.iter().map(|block| Query::Block(*block)))
                .collect();
            self.listed = listed;
            context
                .shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .graph
                .want(Owner::Version, queries);
        }
    }

    /// Recomputes the status of every watched block whose inputs changed. A status that
    /// fails is remembered with the inputs it failed with and not computed again until they
    /// change, which their own events announce. A transient failure (a request to the server
    /// that broke off or timed out: nothing announces that it would now succeed) is tried again
    /// when `retry` is set, which the session sets on a backoff; answers whether one awaits it.
    /// A permanent failure, or a transient one that keeps failing, shows its reason in the
    /// status's `error`.
    ///
    /// A checkout whose blocks are still to be written has no other status meanwhile. The device
    /// that last wrote the checkout writes them, once what it sent before is through; another does
    /// after `LEFT_TO_ANOTHER`, or at once where there is no server to hear from the first. They
    /// are for the loop to finish (`unfinished`), unless a command here is at it (`running`).
    pub(super) async fn refresh(
        &mut self,
        context: &mut Context<'_>,
        (now, retry): (Duration, bool),
        running: impl Fn(Uuid) -> bool,
    ) -> bool {
        let mut awaiting = false;
        let watched: HashSet<Uuid> = context
            .shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .version_watch
            .clone();
        let before = self.followed.len();
        self.followed
            .retain(|checkout, _| watched.contains(checkout));
        self.owing.retain(|checkout, _| watched.contains(checkout));
        self.statuses.keep_only(&watched);
        if self.followed.len() != before {
            self.reconcile(context);
        }
        for block in watched {
            let (signature, owes) = {
                let held = context
                    .shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                let revision_of = |block: Option<Uuid>| {
                    block
                        .and_then(|block| held.blocks.get(&block))
                        .map_or(0, |content| content.revision)
                };
                let checkout = checkout_of(&held, block);
                let repository = checkout.as_ref().and_then(|state| state.repository);
                let signature = (
                    held.graph.revision,
                    revision_of(Some(block)),
                    revision_of(repository.map(|repository| repository.0)),
                    context.peer.keys().revision(),
                );
                let owes = checkout.map(|state| (strays(&held.graph, block, &state), state));
                let owes = owes.filter(|(strays, state)| state.unwritten() || !strays.is_empty());
                (signature, owes)
            };
            if let Some((strays, state)) = owes
                && let Some(BlockRef(repository)) = state.repository
            {
                // Writing them reads where they are.
                self.follow(context, block, &state, repository).await;
                let online = context.peer.is_attached();
                let turn = state.unwritten().then_some(state.written.turn);
                let found = (turn, strays, online);
                if self
                    .owing
                    .get(&block)
                    .is_none_or(|owed| owed.found != found)
                {
                    let owing = Owing {
                        found,
                        since: now,
                        given: false,
                    };
                    self.owing.insert(block, owing);
                }
                let head = context.peer.local_head(block);
                let ours = head == context.peer.known_remote_head(block);
                let sent = context.peer.pending().operations == 0;
                let owed = self.owing.get_mut(&block).expect("just put");
                let due = !online || ours && sent || now >= owed.since + LEFT_TO_ANOTHER;
                // A root that lists no blocks is asked once.
                let again = retry && state.unwritten();
                if due && (again || !owed.given) && !running(block) {
                    owed.given = true;
                    self.unfinished.push(block);
                }
                awaiting |= state.unwritten() || !owed.given;
                if state.unwritten() {
                    show_status(context, block, |entry| VersionStatus {
                        busy: running(block),
                        ..entry.clone()
                    });
                    continue;
                }
            } else {
                self.owing.remove(&block);
            }
            match self.statuses.due(block, signature, retry) {
                Due::Current => continue,
                Due::Waiting { transient } => {
                    awaiting |= transient;
                    continue;
                }
                Due::Compute => {}
            }
            match self.status(context, block).await {
                Ok(status) => {
                    let shown = self.statuses.computed(block, signature);
                    show_status(context, block, |entry| {
                        let error = match entry.error.take() {
                            Some(error) if Some(&error) == shown.as_ref() => None,
                            error => error,
                        };
                        VersionStatus {
                            busy: running(block),
                            error,
                            ..status
                        }
                    });
                }
                Err(failure) => {
                    awaiting |= failure.transient();
                    if let Some(message) = self.statuses.failed(block, signature, failure) {
                        show_status(context, block, |entry| VersionStatus {
                            error: Some(message),
                            ..entry.clone()
                        });
                    }
                }
            }
        }
        awaiting
    }

    pub(super) fn reconnected(&mut self) {
        self.statuses.reconnected();
    }

    pub(super) fn announced(&mut self) {
        self.statuses.announced();
    }

    /// How many blocks the change `id` changed, which never differs for one change.
    async fn unsaved(&mut self, peer: &Peer<Store>, id: CommitId) -> Result<usize, Failure> {
        if let Some(count) = self.unsaved.get(&id) {
            return Ok(*count);
        }
        let parent = self.commit_of(peer, id).await?.parents.first().copied();
        let base = self.tree(peer, parent).await?;
        let count = be_block_vcs::diff(&base, &self.tree(peer, Some(id)).await?).len();
        self.unsaved.insert(id, count);
        Ok(count)
    }

    async fn status(
        &mut self,
        context: &mut Context<'_>,
        block: Uuid,
    ) -> Result<VersionStatus, Failure> {
        let (checkout, repository) = {
            let held = context
                .shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            (
                checkout_of(&held, block),
                content_of::<Repository>(&held, block),
            )
        };
        if let Some(repository) = repository {
            return Ok(VersionStatus {
                branches: branches(&repository),
                log: self
                    .log(
                        context.peer,
                        repository.branches.values().copied().collect(),
                    )
                    .await,
                operations: operations(&repository),
                ..VersionStatus::default()
            });
        }
        let Some((state, repository_id)) = checkout.and_then(|state| {
            let BlockRef(repository) = state.repository?;
            Some((state, repository))
        }) else {
            if self.followed.remove(&block).is_some() {
                self.reconcile(context);
            }
            return Ok(VersionStatus::default());
        };
        self.follow(context, block, &state, repository_id).await;
        let repository = {
            let held = context
                .shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            content_of::<Repository>(&held, repository_id)
        };
        let (_, working) = self.live(context, block, &state).await?;
        let commit = match state.working() {
            Some(id) => Some(self.commit_of(context.peer, id).await?),
            None => None,
        };
        let parent = commit
            .as_ref()
            .and_then(|commit| commit.parents.first().copied());
        let parent_tree = self.tree(context.peer, parent).await?;
        let changes = with_graph(context.shared, |graph| {
            changes(graph, &working, &parent_tree, block)
        });
        let head = repository
            .as_ref()
            .and_then(|repository| repository.branch(&state.branch));
        let current = state
            .working()
            .zip(commit)
            .map(|(id, commit)| version_commit(id, &commit, !working.tree.conflicts.is_empty()));
        let mut branches = repository.as_ref().map(branches).unwrap_or_default();
        for (name, change) in state.changes.iter() {
            let unsaved = match *name == state.branch {
                true => changes.len(),
                false => self.unsaved(context.peer, *change).await?,
            };
            let unsaved = u32::try_from(unsaved).unwrap_or(u32::MAX);
            match branches.iter_mut().find(|branch| branch.name == *name) {
                Some(branch) => branch.unsaved = unsaved,
                None if self.is_empty(context.peer, *change).await? => {}
                None => branches.push(VersionBranch {
                    name: name.clone(),
                    head: None,
                    unsaved,
                }),
            }
        }
        Ok(VersionStatus {
            behind: repository.is_some() && head.is_some() && head != parent,
            branches,
            changes,
            working: current,
            log: self.log(context.peer, head.into_iter().collect()).await,
            operations: repository.as_ref().map(operations).unwrap_or_default(),
            ..VersionStatus::default()
        })
    }

    async fn follow(
        &mut self,
        context: &mut Context<'_>,
        checkout: Uuid,
        state: &Checkout,
        repository: Uuid,
    ) {
        context
            .replicas
            .open(
                (context.peer, context.shared),
                repository,
                Repository::CONTENT_TYPE,
                true,
            )
            .await;
        let mut blocks: HashSet<Uuid> = [checkout, repository].into_iter().collect();
        // Those a move took out may be edited still (`strays`).
        blocks.extend(state.clean.keys());
        if let Some(BlockRef(root)) = state.root {
            blocks.extend(with_graph(context.shared, |graph| graph.subtree(root)));
        }
        self.followed.insert(
            checkout,
            Followed {
                root: state.root.map(|root| root.0),
                blocks,
                changes: state.changes.values().copied().collect(),
            },
        );
        self.reconcile(context);
    }

    async fn log(&mut self, peer: &Peer<Store>, heads: Vec<CommitId>) -> Vec<VersionCommit> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        let mut frontier = heads;
        while let Some(commit) = frontier.pop() {
            if found.len() >= LOG_LENGTH || !seen.insert(commit) {
                continue;
            }
            let Ok(loaded) = self.commit_of(peer, commit).await else {
                continue;
            };
            frontier.extend(loaded.parents.iter().copied());
            let conflicted = self
                .tree(peer, Some(commit))
                .await
                .is_ok_and(|tree| !tree.conflicts.is_empty());
            found.push(version_commit(commit, &loaded, conflicted));
        }
        found.sort_by_key(|commit| std::cmp::Reverse(commit.time));
        found
    }
}

fn version_commit(id: CommitId, commit: &Commit, conflicted: bool) -> VersionCommit {
    VersionCommit {
        id: *id.hash().as_bytes(),
        change: commit.change_id(id).uuid(),
        parents: commit
            .parents
            .iter()
            .map(|parent| *parent.hash().as_bytes())
            .collect(),
        author: commit.author,
        time: commit.time,
        message: be_block_vcs::message_of(commit)
            .unwrap_or_default()
            .to_owned(),
        conflicted,
    }
}

fn operations(repository: &Repository) -> Vec<VersionOperation> {
    let undone = repository.undone();
    repository
        .operations
        .iter()
        .rev()
        .take(LOG_LENGTH)
        .map(|item| &item.value)
        .map(|operation| VersionOperation {
            id: operation.id,
            time: operation.time,
            author: operation.author,
            description: operation.action.describe(),
            undone: undone.contains(&operation.id),
        })
        .collect()
}

fn branches(repository: &Repository) -> Vec<VersionBranch> {
    repository
        .branches
        .iter()
        .map(|(name, head)| VersionBranch {
            name: name.clone(),
            head: Some(*head.hash().as_bytes()),
            unsaved: 0,
        })
        .collect()
}

fn checkout_of(shared: &Shared, block: Uuid) -> Option<Checkout> {
    content_of::<Checkout>(shared, block)
}

fn content_of<R: Root + Model>(shared: &Shared, block: Uuid) -> Option<R> {
    let content = shared.blocks.get(&block)?;
    if content.content_type != R::CONTENT_TYPE {
        return None;
    }
    Document::<R>::decode(content.bytes())
        .ok()
        .map(|document| document.root())
}

pub(super) fn with_graph<T>(shared: &Arc<Mutex<Shared>>, read: impl FnOnce(&Graph) -> T) -> T {
    read(&shared.lock().unwrap_or_else(PoisonError::into_inner).graph)
}

/// The blocks of the checkout's tree as they are now.
fn scan(graph: &Graph, checkout: Uuid, state: &Checkout, saved: &Tree) -> Vec<Scanned> {
    let Some(BlockRef(root)) = state.root else {
        return Vec::new();
    };
    let scope = scope(checkout);
    graph
        .subtree(root)
        .into_iter()
        .filter_map(|real| {
            let node = graph.get(real)?;
            // A thumbnail is no part of what a snapshot keeps: each block draws its own.
            if node.content_type == be_block_graph::THUMBNAIL_TYPE {
                return None;
            }
            let local = graph.to_local(scope, real);
            let parent = match real == root {
                true => None,
                false => node
                    .parent
                    .and_then(BlockParent::block)
                    .map(|parent| graph.to_local(scope, parent)),
            };
            let clean = match node.head {
                Some(_) => state.clean.get(&real) == Some(&node.head),
                None => saved
                    .entries
                    .get(&local)
                    .is_some_and(|entry| entry.content.is_none()),
            };
            Some(Scanned {
                local,
                real,
                parent,
                content_type: node.content_type,
                metadata: stripped(&node.metadata),
                head: node.head,
                clean,
            })
        })
        .collect()
}

fn changes(graph: &Graph, working: &Working, parent: &Tree, checkout: Uuid) -> Vec<VersionChange> {
    let scope = scope(checkout);
    be_block_vcs::diff(parent, &working.tree)
        .into_iter()
        .filter_map(|difference| {
            let (kind, entry) = match difference.change {
                be_block_vcs::Change::Added => (
                    VersionChangeKind::Added,
                    working.tree.entries.get(&difference.block)?,
                ),
                be_block_vcs::Change::Removed => (
                    VersionChangeKind::Removed,
                    parent.entries.get(&difference.block)?,
                ),
                be_block_vcs::Change::Changed { content, .. } => (
                    match content {
                        true => VersionChangeKind::Modified,
                        false => VersionChangeKind::Moved,
                    },
                    working.tree.entries.get(&difference.block)?,
                ),
            };
            let real = working
                .real
                .get(&difference.block)
                .copied()
                .unwrap_or_else(|| graph.to_real(scope, difference.block, BlockIdRole::Existing));
            Some(VersionChange {
                block_id: real,
                block_type: entry.content_type,
                name: entry.metadata.name(),
                kind,
            })
        })
        .collect()
}

/// Whether a move took `block` out of what `checkout` shows: it lies in the checkout beside its
/// root, where whoever has the checkout has it still.
fn is_out(graph: &Graph, checkout: Uuid, state: &Checkout, block: Uuid) -> bool {
    let root = state.root.as_ref();
    root.is_some_and(|root| !graph.is_within(block, root.0)) && graph.is_within(block, checkout)
}

/// The head each block had that a move took out. One edited since, as on a device that had yet to
/// hear of the move, has another (`strays`).
fn left(graph: &Graph, checkout: Uuid, state: &Checkout) -> BTreeMap<Uuid, Option<CommitId>> {
    let clean = state.clean.iter();
    let left = clean.filter(|(block, _)| is_out(graph, checkout, state, **block));
    left.map(|(block, head)| (*block, *head)).collect()
}

/// The blocks taken out of what a checkout shows and edited since, with the head of each.
fn strays(graph: &Graph, checkout: Uuid, state: &Checkout) -> Vec<(Uuid, CommitId)> {
    let head = |block| graph.get(block).and_then(|node| node.head);
    let left = left(graph, checkout, state).into_iter();
    left.filter_map(|(block, was)| Some((block, head(block).filter(|head| Some(*head) != was)?)))
        .collect()
}

fn clean_heads(working: &Working, tree: &Tree) -> BTreeMap<Uuid, Option<CommitId>> {
    working
        .real
        .iter()
        .filter(|(local, _)| tree.entries.contains_key(*local))
        .filter_map(|(_, real)| Some((*real, *working.heads.get(real)?)))
        .collect()
}

async fn refresh_heads(context: &mut Context<'_>) -> Result<(), String> {
    context
        .shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .graph
        .relist_owner(Owner::Version);
    super::worker::fetch_listings(context.peer, context.shared).await;
    Ok(())
}

/// Has the graph and the open replicas hold what the server has of the blocks under `checkout`,
/// as this device knows from sending it: the loop lists it, and a replica takes it, only later.
async fn catch_up(context: &mut Context<'_>, checkout: Uuid) -> Result<(), String> {
    let heads: Vec<(Uuid, Option<CommitId>)> = with_graph(context.shared, |graph| {
        let blocks = graph.subtree(checkout).into_iter();
        blocks
            .filter_map(|block| Some((block, graph.get(block)?.head)))
            .collect()
    });
    for (block, listed) in heads {
        let known = context.peer.known_remote_head(block);
        let sent = context.peer.is_attached() && context.peer.pending_commits(block).is_empty();
        if sent && known.is_some() && known != listed {
            let summary = context.peer.summary(block).await.map_err(failed)?;
            put_summary(context, &summary);
            if let Some(head) = summary.head {
                settle(context, block, head).await?;
            }
        }
    }
    Ok(())
}

/// The head a command reads and writes over: the server's while attached, where this device's
/// edits are sent before the command writes over them, or offline the newest this device holds,
/// whose write waits in the outbox behind them.
async fn head_here(peer: &Peer<Store>, block: Uuid) -> Result<Option<CommitId>, String> {
    let held = match peer.is_attached() {
        true => None,
        false => peer.held_head(block),
    };
    match held {
        Some(head) => Ok(Some(head)),
        None => peer.newest_head(block).await.map_err(failed),
    }
}

async fn read<R: Root + Model + Default>(
    peer: &Peer<Store>,
    block: Uuid,
) -> Result<(R, Option<CommitId>), String> {
    let head = head_here(peer, block).await?;
    let content = match head {
        Some(head) => peer
            .open_commit::<Document<R>>(block, head)
            .await
            .map_err(failed)?
            .root(),
        None => R::default(),
    };
    Ok((content, head))
}

async fn change<R: Root + Model + Default>(
    context: &mut Context<'_>,
    block: Uuid,
    edit: impl Fn(&mut R) -> Result<(), String>,
) -> Result<(), String> {
    for _ in 0..8 {
        let (mut content, head) = read::<R>(context.peer, block).await?;
        edit(&mut content)?;
        let document = Document::new(&content);
        match context
            .peer
            .save(block, &document, head)
            .await
            .map_err(failed)?
        {
            Saved::Published(head) | Saved::Unchanged(head) | Saved::Kept(head) => {
                settle(context, block, head).await?;
                return Ok(());
            }
            Saved::Rejected { .. } => {}
        }
    }
    Err("Someone else kept changing it at the same time. Try again.".into())
}

/// Refused where an edit made in `checkout` was never answered: what is sealed would lack it.
async fn answered(context: &mut Context<'_>, checkout: Uuid) -> Result<(), String> {
    let ctx = (context.peer, context.shared);
    context.replicas.answered(ctx, checkout).await
}

fn is_checkout(context: &Context<'_>, block: Uuid) -> bool {
    with_graph(context.shared, |graph| {
        let node = graph.get(block);
        node.is_some_and(|node| node.content_type == Checkout::CONTENT_TYPE)
    })
}

/// `change` of a `checkout` as it was `read`: refused where another device has it show or keep
/// another change by now.
async fn change_as_read(
    context: &mut Context<'_>,
    checkout: Uuid,
    read: &Checkout,
    edit: impl Fn(&mut Checkout),
) -> Result<(), String> {
    change::<Checkout>(context, checkout, |held| {
        if (&held.branch, &held.changes, &held.written)
            != (&read.branch, &read.changes, &read.written)
        {
            return Err(MOVED.into());
        }
        edit(held);
        Ok(())
    })
    .await
}

/// Has `checkout` keep the change `to` of `branch`, which was gone from the `repository`, in place
/// of `from`: beside another (`apart`) where there is one of that name by now.
async fn put_change(
    context: &mut Context<'_>,
    (checkout, repository): (Uuid, &Repository),
    branch: &str,
    (from, to): (Option<CommitId>, Option<CommitId>),
) -> Result<(), String> {
    change::<Checkout>(context, checkout, |held| {
        if let Some(from) = from {
            for name in [branch.to_owned(), apart(branch, from)] {
                if held.change(&name) == Some(from) {
                    held.set_change(&name, None);
                }
            }
        }
        if let Some(to) = to {
            let taken = held.change(branch).is_some() || repository.branch(branch).is_some();
            let beside = taken.then(|| apart(branch, to));
            held.set_change(beside.as_deref().unwrap_or(branch), Some(to));
        }
        Ok(())
    })
    .await
}

/// A change to what a container lists, made through its type.
struct Relisting {
    parent: Uuid,
    content_type: Uuid,
    change: be_sdk_type_api::Change,
}

impl Relisting {
    /// None for a parent that lists nothing.
    fn of(
        context: &Context<'_>,
        parent: BlockParent,
        change: be_block_content::ChildChange,
    ) -> Result<Option<Self>, String> {
        let BlockParent::Block(parent) = parent else {
            return Ok(None);
        };
        let content_type = with_graph(context.shared, |graph| {
            graph.get(parent).map(|node| node.content_type)
        })
        .ok_or("Version control can only put a block somewhere it knows.")?;
        let mut change = be_sdk_type_api::Change::Child(change);
        with_graph(context.shared, |graph| graph.localize(parent, &mut change));
        Ok(Some(Self {
            parent,
            content_type,
            change,
        }))
    }

    /// What the container holds once it is made, over which head, or why its type refuses it.
    async fn made(&self, context: &mut Context<'_>) -> Result<(Option<CommitId>, Vec<u8>), String> {
        let head = head_here(context.peer, self.parent).await?;
        let current = match head {
            Some(head) => {
                let commit = context.peer.load_head(self.parent, head).await;
                let manifest = commit.map_err(failed)?.manifest;
                let read = context.peer.read_manifest(&manifest).await;
                Some(read.map_err(failed)?)
            }
            None => None,
        };
        // A child change can be a sequence edit (a block URL rewritten in text), whose ids are
        // the client's: this process's own random client keeps them apart from every other
        // device's, where a fixed one would collide.
        let client = be_block_content::be_block_model::local_client();
        let ctx = (context.peer, context.shared);
        let bytes = context
            .replicas
            .apply(ctx, self.content_type, current, client, self.change.clone())
            .await?
            .ok_or(match self.change {
                be_sdk_type_api::Change::Child(
                    be_block_content::ChildChange::Delete(_)
                    | be_block_content::ChildChange::Replace { .. },
                ) => "That place no longer lists that block.",
                _ => "That place cannot hold another block.",
            })?;
        Ok((head, bytes))
    }
}

/// Whether `parent` takes `change`, or why not: asked before anything is made that `relist` is
/// to list there.
async fn takes(
    context: &mut Context<'_>,
    parent: BlockParent,
    change: be_block_content::ChildChange,
) -> Result<(), String> {
    if let Some(relisting) = Relisting::of(context, parent, change)? {
        relisting.made(context).await?;
    }
    Ok(())
}

async fn relist(
    context: &mut Context<'_>,
    parent: BlockParent,
    change: be_block_content::ChildChange,
) -> Result<(), String> {
    let Some(relisting) = Relisting::of(context, parent, change)? else {
        return Ok(());
    };
    let (parent, content_type) = (relisting.parent, relisting.content_type);
    for _ in 0..8 {
        let (head, bytes) = relisting.made(context).await?;
        let description = context
            .replicas
            .describe((context.peer, context.shared), content_type, &bytes)
            .await
            .ok_or("Version control could not describe that place.")?;
        match context
            .peer
            .write(
                parent,
                Write::encoded(content_type, &bytes, head)
                    .described(description.references, description.derived),
            )
            .await
            .map_err(failed)?
        {
            Saved::Published(head) | Saved::Unchanged(head) | Saved::Kept(head) => {
                return settle(context, parent, head).await;
            }
            Saved::Rejected { .. } => {}
        }
    }
    Err("Someone else kept changing it at the same time. Try again.".into())
}

async fn save_new<R: Root + Model + Default + Clone>(
    context: &mut Context<'_>,
    block: Uuid,
    content: &R,
) -> Result<(), String> {
    change::<R>(context, block, |held| {
        *held = content.clone();
        Ok(())
    })
    .await
}

async fn settle(context: &mut Context<'_>, block: Uuid, head: CommitId) -> Result<(), String> {
    context.replicas.moved_here(block, head).await;
    context
        .shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .graph
        .set_head(block, Some(head));
    Ok(())
}

const MOVED: &str = "Another device moved this checkout at the same time. Try again.";

fn unplaced() -> String {
    "You cannot see where this block is.".to_owned()
}

/// Makes a block under `parent`, or moves there one already made under the same id: a block
/// coming back into the tree, or one another device's command made first.
async fn create(
    context: &mut Context<'_>,
    block: Uuid,
    content_type: Uuid,
    parent: BlockParent,
    metadata: BlockMetadata,
) -> Result<(), String> {
    let summary = match context
        .peer
        .create_block(block, content_type, parent, &metadata, false)
        .await
    {
        Ok(summary) => summary,
        Err(ClientError::Refused(ErrorCode::BlockAlreadyExists, _)) => {
            context
                .peer
                .set_parent(block, parent)
                .await
                .map_err(failed)?;
            context.peer.summary(block).await.map_err(failed)?
        }
        Err(error) => return Err(failed(error)),
    };
    // Made offline, its creation waits in the outbox: read as of the newest revision this
    // device knows, as offline answers are, and the listings it belongs in hold it until the
    // drain sends it, as one the host made does.
    let uncreated = context.peer.uncreated(block);
    let summary = match uncreated {
        true => context.peer.summary(block).await.map_err(failed)?,
        false => summary,
    };
    let node = node_of(context.peer, &summary);
    let mut held = context
        .shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    held.graph.put(node, summary.changed);
    if uncreated {
        held.graph.made(block);
    }
    Ok(())
}

async fn set_parent(
    context: &mut Context<'_>,
    block: Uuid,
    parent: BlockParent,
) -> Result<(), String> {
    context
        .peer
        .set_parent(block, parent)
        .await
        .map_err(failed)?;
    let summary = context.peer.summary(block).await.map_err(failed)?;
    put_summary(context, &summary);
    Ok(())
}

fn put_summary(context: &Context<'_>, summary: &be_block_protocol::BlockSummary) {
    let node = node_of(context.peer, summary);
    with_shared(context, |shared| shared.graph.put(node, summary.changed));
}

fn with_shared<T>(context: &Context<'_>, on: impl FnOnce(&mut Shared) -> T) -> T {
    on(&mut context
        .shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner))
}

/// Holds the next version command's write of a block, once, until the test lets it go: what a
/// test does meanwhile, the loop still running, lands between the command reading the block and
/// writing it (`Shared::before_write`).
#[cfg(test)]
pub(crate) type HeldWrite = (
    tokio::sync::oneshot::Sender<Uuid>,
    tokio::sync::oneshot::Receiver<()>,
);

async fn merge_content(
    context: &mut Context<'_>,
    checkout: Uuid,
    merge: &be_block_vcs::ContentMerge,
) -> Result<
    (
        Option<Manifest>,
        Vec<Uuid>,
        Option<be_block_content::Entries>,
        bool,
    ),
    String,
> {
    let merged = context
        .replicas
        .merge(
            (context.peer, context.shared),
            merge.content_type,
            [&merge.base, &merge.ours, &merge.theirs].map(Option::as_ref),
        )
        .await;
    let merged = match merged {
        // Ours stays, as where the type cannot merge them.
        Err(ClientError::Content(_)) => None,
        merged => merged.map_err(failed)?,
    };
    let Some(merged) = merged else {
        return Ok((merge.ours.clone(), Vec::new(), None, true));
    };
    let manifest = context
        .peer
        .write_content(checkout, merge.content_type, merged.parts())
        .await
        .map_err(failed)?;
    Ok((
        Some(manifest),
        merged.content.references.clone(),
        Some(merged.content.derived.clone()),
        merged.conflicts > 0,
    ))
}

/// The objects of the contents `tree` names that `known` does not name.
async fn tree_objects(peer: &Peer<Store>, tree: &Tree, known: &Tree) -> Result<Vec<Hash>, String> {
    let known: Vec<&Manifest> = known.manifests().collect();
    let mut objects = Vec::new();
    for manifest in tree.manifests() {
        if !known.contains(&manifest) {
            objects.extend(peer.objects_of(manifest).await.map_err(failed)?);
        }
    }
    Ok(objects)
}
