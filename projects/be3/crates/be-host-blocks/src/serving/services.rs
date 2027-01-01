use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use be_lib_stable_hash::HashMap;

use be_sdk_api::AccessListing;
use be_sdk_api::BlockIdRole;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::Failure;
use be_sdk_api::FileSave;
use be_sdk_api::ImportedBlock;
use be_sdk_api::PastedBlock;
use be_sdk_api::Revision;
use be_sdk_api::RevisionsPage;
use be_sdk_api::host_services::embed::Call;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::Outcome;
use be_sdk_api::ops::Reply;
use be_sdk_api::{BlockAgent, SecretText};
use futures_util::TryFutureExt;
use uuid::Uuid;

use crate::transfers::{Changes, UNLISTED_WAIT};

use super::{
    InstanceBlocks, InstanceRole, ServedEvent, Serving, ServingHost, can_view, editable, looked_up,
};
use be_host_base::host;
use be_host_stack::{Query, files, revisions};

type Visit<'a> = dyn FnMut(&mut Uuid) + 'a;

/// Whether the work of a call is no longer wanted. Clones share it.
#[derive(Clone, Default)]
struct Aborted(Arc<AtomicBool>);

impl Aborted {
    fn abort(&self) {
        self.0.store(true, Ordering::Release);
    }

    fn aborted(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub struct Delivered {
    epoch: u64,
    instance: EditorInstanceId,
    op: OpId,
    answer: Answer,
}

enum Answer {
    Done(Outcome),
    Previewed(Result<Uuid, Failure>),
    Imported(Result<Option<ImportedBlock>, Failure>),
    Listed(Result<AccessListing, Failure>),
}

struct Work {
    instance: EditorInstanceId,
    aborted: Aborted,
}

#[derive(Default)]
pub struct Services {
    serving: HashMap<OpId, Work>,
    pub answers: Vec<(OpId, Outcome)>,
    /// What an app without `sharing` asked to open to anyone inside on a block it made, held
    /// until the server takes the create (`Serving::settle_openings`).
    pub openings: Vec<Opening>,
    /// Calls held until the stack knows the blocks they name (`Serving::serve_held`).
    held: Vec<Held>,
    /// What each instance's last paste read, which it goes on to move or to refer to: the stack
    /// keeps that for it.
    pasted: HashMap<EditorInstanceId, Vec<Query>>,
}

/// A call held until the stack knows `blocks`, which the call reads where they are not shown too
/// (`needed`): the stack holds only blocks something shows, so of one it does not hold it cannot
/// say whether this account may view it.
struct Held {
    instance: EditorInstanceId,
    op: OpId,
    call: Call,
    reads: Vec<Query>,
    /// When, by the frame clock, it was asked: it gives up once it waited `UNLISTED_WAIT`.
    since: Duration,
    aborted: Aborted,
}

/// Whether `call` is of no block and asks nobody: of the app's own files, or the dictionary.
fn is_blockless(call: &Call) -> bool {
    matches!(
        call,
        Call::ReadData { .. } | Call::ListData { .. } | Call::LookUp { .. }
    )
}

/// The op of `call` and what it reads, of one that may name blocks nothing here shows: one copied
/// on another device, or from an editor closed since. A paste also reads whether what its blocks
/// were cut from still refers to them.
fn needed(call: &Call) -> Option<(OpId, Vec<Query>)> {
    let (op, block) = match call {
        Call::PasteBlocks { reply, blocks, .. } => {
            let holders = blocks.iter().copied().filter_map(crate::cuts::holder);
            let reads = (blocks.iter().copied().map(Query::Block))
                .chain(holders.map(Query::References))
                .collect();
            return Some((reply.op(), reads));
        }
        Call::CopyBlocks { reply, source, .. } => (reply.op(), source),
        Call::ExportBlock { reply, block } => (reply.op(), block),
        Call::ReadPlainFile { reply, block } => (reply.op(), block),
        _ => return None,
    };
    Some((op, vec![Query::Block(*block)]))
}

/// Answers `call`, whose blocks the stack never came to know (`needed`), that it failed. It did
/// nothing: what a paste would have moved is still cut.
fn given_up(call: Call) -> (OpId, Outcome) {
    let why = "This device couldn't read what it needs for that. Try again once you're online.";
    let failed = Failure::Failed(why.to_owned());
    match call {
        Call::PasteBlocks { reply, .. } => reply.answer(&Err(failed)),
        Call::CopyBlocks { reply, .. } => reply.answer(&Err(failed)),
        Call::ReadPlainFile { reply, .. } => reply.answer(&Err(failed)),
        Call::ExportBlock { reply, .. } => reply.answer(&FileSave::Failed(why.to_owned())),
        call => call.refuse(OpError::Canceled),
    }
}

/// Why `block` could not be read, if it could not.
fn unread(block: Uuid) -> Option<Failure> {
    be_host_stack::failure(Query::Block(block)).map(Failure::Failed)
}

/// Why this account may not read `block`, or could not be told whether it may.
fn refused(block: Uuid) -> Option<Failure> {
    unread(block).or_else(|| (!can_view(block)).then_some(Failure::Denied))
}

/// A `set-access` held until the block it opens is the server's (`Services::openings`).
pub struct Opening {
    block: Uuid,
    access: be_block_graph::Access,
    created_by: Option<String>,
    answering: Answering<Result<(), Failure>>,
}

/// Where a block an app made stands for opening it: the server's and still the app's, only
/// this device's so far, or not the app's (the host dropped the create, or the server's own
/// block took its place).
enum Made {
    Taken,
    Waiting,
    Lost,
}

fn made_state(block: Uuid, created_by: &Option<String>) -> Made {
    let Some(node) = be_host_stack::node(block) else {
        return Made::Lost;
    };
    let ours = node.metadata.get(&be_block_content::CREATED_BY) == *created_by
        && node.author.is_some()
        && node.author == be_host_stack::account();
    match (ours, node.changed > 0) {
        (false, _) => Made::Lost,
        (true, true) => Made::Taken,
        (true, false) => Made::Waiting,
    }
}

struct Answering<T> {
    sender: host::Post<Delivered>,
    epoch: u64,
    instance: EditorInstanceId,
    reply: Reply<T>,
    aborted: Aborted,
}

impl<T> Answering<T> {
    fn withdrawn(&self) -> bool {
        self.aborted.aborted()
    }

    fn wanted(&self) -> impl Fn() -> bool + Send + 'static {
        let aborted = self.aborted.clone();
        move || !aborted.aborted()
    }

    fn deliver(self, answer: Answer) {
        self.sender.send(Delivered {
            epoch: self.epoch,
            instance: self.instance,
            op: self.reply.into_op(),
            answer,
        });
    }
}

impl<T: be_wasm_schema::Encode> Answering<T> {
    fn send(self, answer: T) {
        if !self.withdrawn() {
            let outcome = Outcome::returned(&answer);
            self.deliver(Answer::Done(outcome));
        }
    }
}

impl<T: be_wasm_schema::Encode + 'static> Answering<Result<T, Failure>> {
    /// Sends what `asked` answers, once it does.
    fn send_once(self, asked: impl be_host_stack::Request<Result<T, String>>) {
        be_host_stack::spawn_request(async move { self.send_or_fail(asked.await) });
    }

    fn send_or_fail(self, answer: Result<T, String>) {
        self.send(answer.map_err(Failure::Failed));
    }
}

/// The revisions last sent an instance of each block it listed, with the sequence of that page
/// (`revisions-page`): a listing asked after it is sent only what changed. At most
/// `LISTED_REVISIONS` blocks; one let go is sent whole when listed again.
#[derive(Clone, Default)]
pub struct ListedRevisions(std::sync::Arc<std::sync::Mutex<Listed>>);

/// The pages last sent an instance, by block.
#[derive(Default)]
struct Listed {
    sent: HashMap<Uuid, (u64, Vec<Revision>)>,
}

const LISTED_REVISIONS: usize = 8;

/// The sequence the next page takes, across every instance in the process: never one sent
/// before, so a `since` from a page let go, or another instance's, never names a later one.
static NEXT_PAGE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl ListedRevisions {
    /// The page to send for `block`'s revisions `now`: what changed since `since` where that is
    /// the last page sent, else all of them. `now` is kept as the page sent.
    pub fn page(&self, block: Uuid, since: Option<u64>, now: Vec<Revision>) -> RevisionsPage {
        let mut listed = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let sequence = NEXT_PAGE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sent = &mut listed.sent;
        let last = sent.remove(&block);
        let page = match last {
            Some((last, before)) if Some(last) == since => {
                let before: HashMap<[u8; 32], Revision> = before
                    .into_iter()
                    .map(|revision| (revision.commit, revision))
                    .collect();
                let listed: be_lib_stable_hash::HashSet<[u8; 32]> =
                    now.iter().map(|revision| revision.commit).collect();
                RevisionsPage {
                    sequence,
                    whole: false,
                    revisions: now
                        .iter()
                        .filter(|revision| before.get(&revision.commit) != Some(*revision))
                        .cloned()
                        .collect(),
                    removed: before
                        .into_keys()
                        .filter(|commit| !listed.contains(commit))
                        .collect(),
                }
            }
            _ => RevisionsPage {
                sequence,
                whole: true,
                revisions: now.clone(),
                removed: Vec::new(),
            },
        };
        if sent.len() >= LISTED_REVISIONS {
            sent.clear();
        }
        sent.insert(block, (sequence, now));
        page
    }
}

/// A revision preview an editor holds (`revision-preview`): the preview once it opened, and
/// the editor's `opened` while it waits.
#[derive(Default)]
pub struct RevisionPreview {
    opened: Option<Result<Uuid, Failure>>,
    asked: Option<Reply<Result<Uuid, Failure>>>,
}

impl RevisionPreview {
    /// The preview's block, once it opened.
    pub fn block(&self) -> Option<Uuid> {
        self.opened.as_ref()?.as_ref().ok().copied()
    }
}

impl Answering<Result<Option<ImportedBlock>, Failure>> {
    fn imported(self, imported: Result<Option<ImportedBlock>, String>) {
        if !self.withdrawn() {
            self.deliver(Answer::Imported(imported.map_err(Failure::Failed)));
        }
    }
}

impl Answering<Result<AccessListing, Failure>> {
    fn listed(self, listed: Result<AccessListing, String>) {
        if !self.withdrawn() {
            self.deliver(Answer::Listed(listed.map_err(Failure::Failed)));
        }
    }
}

impl Serving {
    /// The editor dropped a revision preview, or gave up on its `opened`: a dropped preview
    /// closes, and one still opening closes once it opens. Answers whether `op` was either.
    pub(super) fn preview_ended(&mut self, op: OpId) -> bool {
        for entry in self.blocks.values_mut() {
            if let Some(preview) = entry.revision_previews.remove(&op) {
                if let Some(block) = preview.block() {
                    revisions::release(block);
                }
                if let Some(work) = self.services.serving.remove(&op) {
                    work.aborted.abort();
                }
                return true;
            }
            let asked = entry
                .revision_previews
                .values_mut()
                .find(|preview| preview.asked.as_ref().map(Reply::op) == Some(op));
            if let Some(preview) = asked {
                preview.asked = None;
                return true;
            }
        }
        false
    }

    fn work(&mut self, instance: EditorInstanceId, op: OpId) -> Aborted {
        let aborted = Aborted::default();
        let work = Work {
            instance,
            aborted: aborted.clone(),
        };
        self.services.serving.insert(op, work);
        aborted
    }

    fn answering<T>(&mut self, instance: EditorInstanceId, reply: Reply<T>) -> Answering<T> {
        let aborted = self.work(instance, reply.op());
        Answering {
            sender: self.mail.answers.1.clone(),
            epoch: self.epoch,
            instance,
            reply,
            aborted,
        }
    }

    fn answer_now<T: be_wasm_schema::Encode>(&mut self, reply: Reply<T>, answer: T) {
        self.services.answers.push(reply.answer(&answer));
    }

    fn refuse(&mut self, call: Call, error: OpError) {
        self.services.answers.push(call.refuse(error));
    }

    /// Blocks' agents are only for an app whose manifest sets `block_agents`, and an agent only
    /// for the block the instance shows or one below it, or a block the app made that still sits
    /// alone in the person's Unfiled (a terminal the boat app made,
    /// `be_host_stack::made_by_app_in_unfiled`), so an app cannot mint credentials for another
    /// place the person manages.
    fn refuses_block_agents(&self, instance: EditorInstanceId, call: &Call) -> bool {
        match call {
            Call::CreateBlockAgent { block, .. } => {
                let own = self
                    .blocks
                    .get(&instance)
                    .and_then(|entry| entry.role.block())
                    .map(|own| own.id);
                let block = *block;
                let made_here = !self.app_id.is_empty()
                    && be_host_stack::made_by_app_in_unfiled(block, &self.app_id);
                !self.block_agents
                    || (!made_here
                        && own.is_none_or(|own| {
                            !be_host_stack::with_graph(|graph| graph.is_within(block, own))
                                .unwrap_or(false)
                        }))
            }
            Call::RotateAgentToken { .. }
            | Call::RemoveAgent { .. }
            | Call::TerminalHostBinary { .. }
            | Call::TerminalHostBuild { .. } => !self.block_agents,
            _ => false,
        }
    }

    /// Granting or revealing access is only for an app whose manifest sets `sharing`, so an app
    /// the person opened cannot share what it shows, or read who has it or its links, unasked.
    /// Any app may open a block it just made to anyone inside (`set-access` of `ANYONE_INSIDE`
    /// at View or below, on a block it made in this run), as the editor framework does for a
    /// settings kind every member reads: that names no one, though the app can copy what it reads into such a block.
    fn refuses_sharing(&self, instance: EditorInstanceId, call: &Call) -> bool {
        if self.sharing {
            return false;
        }
        match call {
            Call::SetAccess {
                block,
                account,
                access,
                ..
            } => {
                let opening = *account == be_block_graph::ANYONE_INSIDE
                    && be_host_stack::app_graph::access_of(*access) > be_block_graph::Access::None
                    && be_host_stack::app_graph::access_of(*access) <= be_block_graph::Access::View;
                let block = *block;
                // Whether the server took it, and the block is still the app's, the call
                // waits on (`made_state`).
                let made = self
                    .blocks
                    .get(&instance)
                    .is_some_and(|entry| entry.made.contains(&block));
                !(opening && made)
            }
            Call::ListAccess { .. }
            | Call::TransferOwnership { .. }
            | Call::AcceptOwnership { .. }
            | Call::ListShareLinks { .. }
            | Call::MakeShareLink { .. }
            | Call::RevokeShareLink { .. }
            | Call::MakeContactLink { .. } => true,
            _ => false,
        }
    }

    /// Each opening held for a block an app made (`Services::openings`) once the graph moved:
    /// made once the server took the create and the block is still the app's, refused once it
    /// is not, held while the create is this device's alone.
    pub fn settle_openings(&mut self) {
        for opening in std::mem::take(&mut self.services.openings) {
            if opening.answering.withdrawn() {
                continue;
            }
            match made_state(opening.block, &opening.created_by) {
                Made::Waiting => self.services.openings.push(opening),
                Made::Lost => opening.answering.send(Err(Failure::Denied)),
                Made::Taken => {
                    let answering = opening.answering;
                    answering.send_once(be_host_stack::calls::set_access(
                        opening.block,
                        be_block_graph::ANYONE_INSIDE,
                        opening.access,
                    ));
                }
            }
        }
    }

    /// Whether `instance` shows a revision preview, which may read but change nothing.
    pub(super) fn previewing(&self, instance: EditorInstanceId) -> bool {
        (self.blocks.get(&instance)).is_some_and(InstanceBlocks::previews_revision)
    }

    /// The block a host component runs on, when `instance` is one: what it may reach of the
    /// graph is that block and the blocks below it.
    pub(super) fn hosting(&self, instance: EditorInstanceId) -> Option<Uuid> {
        match self.blocks.get(&instance)?.role {
            InstanceRole::Host(_, block) => Some(block.id),
            _ => None,
        }
    }

    pub fn serve(
        &mut self,
        host: &mut impl ServingHost,
        instance: EditorInstanceId,
        mut call: Call,
    ) {
        self.scoped(instance, true, &mut |visit| {
            call.visit_block_ids(&mut |id| visit(id))
        });
        // A host component, unattended, makes only calls that are of no block; everything that
        // would ask a person, or reach past its block, is refused.
        if self.hosting(instance).is_some()
            && !is_blockless(&call)
        {
            return self.refuse(call, OpError::Denied);
        }
        if self.previewing(instance)
            && !is_blockless(&call)
        {
            return self.refuse(call, OpError::Denied);
        }
        let Some(asking) = self.blocks.get(&instance) else {
            return self.refuse(call, OpError::Canceled);
        };
        if asking.unattended {
            call = match call {
                Call::PickFile { reply, .. } => return self.answer_now(reply, Ok(None)),
                Call::SaveFile { reply, .. } | Call::ExportBlock { reply, .. } => {
                    return self.answer_now(reply, FileSave::Cancelled);
                }
                Call::ImportBlocks { reply, .. } => return self.answer_now(reply, Ok(None)),
                call => call,
            };
        }
        if !is_blockless(&call) {
            self.given_other(instance);
        }
        if self.refuses_block_agents(instance, &call) || self.refuses_sharing(instance, &call) {
            return self.refuse(call, OpError::Denied);
        }
        if let Some((op, reads)) = needed(&call)
            && !reads.iter().copied().all(looked_up)
        {
            let aborted = self.work(instance, op);
            return self.services.held.push(Held {
                instance,
                op,
                call,
                reads,
                since: be_host_base::host::now(),
                aborted,
            });
        }
        self.run(host, instance, call);
    }

    /// What the calls held for `instance` wait for the stack to know, and what its last paste read.
    pub fn looks_up(&self, instance: EditorInstanceId) -> impl Iterator<Item = Query> + '_ {
        let held = self.services.held.iter();
        let own = held.filter(move |held| held.instance == instance);
        let pasted = self.services.pasted.get(&instance);
        own.map(|held| &held.reads)
            .chain(pasted)
            .flat_map(|reads| reads.iter().copied())
    }

    /// When the first of the calls held gives up, by the frame clock.
    pub fn gives_up_at(&self) -> Option<Duration> {
        let held = self.services.held.iter();
        held.map(|held| held.since + UNLISTED_WAIT).min()
    }

    /// Serves each call held once the stack knows what it reads, or, at `now` by the frame clock,
    /// gives it up.
    pub fn serve_held(&mut self, host: &mut impl ServingHost, now: Duration) {
        for held in std::mem::take(&mut self.services.held) {
            if held.aborted.aborted() {
                continue;
            }
            let known = held.reads.iter().copied().all(looked_up);
            if !known && now < held.since + UNLISTED_WAIT {
                self.services.held.push(held);
                continue;
            }
            self.services.serving.remove(&held.op);
            match known {
                true => self.run(host, held.instance, held.call),
                false => self.services.answers.push(given_up(held.call)),
            }
        }
    }

    fn run(&mut self, host: &mut impl ServingHost, instance: EditorInstanceId, call: Call) {
        if let Call::PasteBlocks { .. } = &call {
            let reads = needed(&call).map(|(_, reads)| reads);
            self.services
                .pasted
                .insert(instance, reads.unwrap_or_default());
        }
        match call {
            Call::ListRevisions {
                reply,
                block,
                since,
            } => {
                let sent = self
                    .blocks
                    .get(&instance)
                    .map(|entry| entry.listed_revisions.clone())
                    .unwrap_or_default();
                let answering = self.answering(instance, reply);
                let listed = revisions::list(block);
                answering.send_once(async move { Ok(sent.page(block, since, listed.await?)) });
            }
            Call::RevisionPreviewNew {
                resource,
                block,
                commit,
            } => {
                let op = resource.op();
                let Some(entry) = self.blocks.get_mut(&instance) else {
                    return;
                };
                entry
                    .revision_previews
                    .insert(op, RevisionPreview::default());
                self.owners.insert(op, instance);
                self.work(instance, op);
                let (sender, epoch) = (self.mail.answers.1.clone(), self.epoch);
                let previewed = revisions::preview(block, commit);
                be_host_stack::spawn_request(async move {
                    sender.send(Delivered {
                        epoch,
                        instance,
                        op,
                        answer: Answer::Previewed(previewed.await.map_err(Failure::Failed)),
                    });
                });
            }
            Call::RevisionPreviewOpened { this, reply } => {
                let Some(preview) = self
                    .blocks
                    .get_mut(&instance)
                    .and_then(|entry| entry.revision_previews.get_mut(&this.op()))
                else {
                    let canceled = (reply.into_op(), Outcome::Err(OpError::Canceled));
                    return self.services.answers.push(canceled);
                };
                match preview.opened.clone() {
                    Some(opened) => {
                        let opened = opened.map(|preview| self.local(instance, preview));
                        self.answer_now(reply, opened);
                    }
                    None => {
                        if let Some(earlier) = preview.asked.replace(reply) {
                            let canceled = (earlier.into_op(), Outcome::Err(OpError::Canceled));
                            self.services.answers.push(canceled);
                        }
                    }
                }
            }
            Call::RestoreRevision {
                reply,
                block,
                commit,
            } => {
                self.answering(instance, reply)
                    .send_once(revisions::restore(block, commit));
            }
            Call::PickFile { reply, filter } => {
                let answering = self.answering(instance, reply);
                let aborted = answering.aborted.clone();
                host.pick_file(
                    instance,
                    filter,
                    Box::new(move || aborted.aborted()),
                    Box::new(move |picked| answering.send(picked)),
                );
            }
            Call::SaveFile { reply, file } => {
                let answering = self.answering(instance, reply);
                host.file_saver(instance)(file, Box::new(move |saved| answering.send(saved)));
            }
            Call::ExportBlock { reply, block } => {
                if let Some(refused) = refused(block) {
                    let why = match refused {
                        Failure::Failed(why) => why,
                        _ => "You can't view this block.".to_owned(),
                    };
                    return self.answer_now(reply, FileSave::Failed(why));
                }
                let answering = self.answering(instance, reply);
                let save = host.file_saver(instance);
                let exported = files::export(block);
                be_host_stack::spawn_request(async move {
                    match exported.await {
                        Ok(_) if answering.withdrawn() => {}
                        Ok(file) => save(file, Box::new(move |saved| answering.send(saved))),
                        Err(error) => answering.send(FileSave::Failed(error)),
                    }
                });
            }
            Call::ReadPlainFile { reply, block } => {
                if let Some(refused) = refused(block) {
                    return self.answer_now(reply, Err(refused));
                }
                self.answering(instance, reply)
                    .send_once(files::plain_file(block));
            }
            Call::FileOfContent {
                reply,
                block_type,
                content,
                name,
            } => {
                let file = files::file_of_content(block_type, content, name);
                self.answering(instance, reply).send_once(file);
            }
            Call::ImportBlocks {
                reply,
                parent,
                kind,
            } => {
                let Some(parent) = be_host_stack::app_graph::parent_of(parent) else {
                    return self.answer_now(reply, Err(Failure::Denied));
                };
                if (parent.block()).is_some_and(|parent| !be_host_stack::may_fill(parent)) {
                    return self.answer_now(reply, Err(Failure::Denied));
                }
                let answering = self.answering(instance, reply);
                let aborted = answering.aborted.clone();
                let created_by = self.created_by();
                let files = kind.and_then(|kind| {
                    crate::apps::files_of(be_host_stack::apps::apps().manifests(), kind)
                });
                let imported = |imported: Result<(Uuid, Uuid), String>, name: String| {
                    imported.map(|(block, block_type)| {
                        Some(ImportedBlock {
                            block_id: block,
                            block_type,
                            name: Some(name),
                        })
                    })
                };
                let pick = move |picked: be_sdk_api::StoredPick| {
                    if answering.withdrawn() {
                        return;
                    }
                    let file = match picked {
                        Ok(Some(file)) => file,
                        Ok(None) => return answering.imported(Ok(None)),
                        Err(error) => return answering.imported(Err(error)),
                    };
                    // Stored for the editor as any file picked is: a block file is read back whole
                    // to parse, any other made a block of the type asked for or that takes it.
                    if kind.is_some()
                        || be_block_content::plain::extension(&file.name)
                            != be_block_client::transfer::EXTENSION
                    {
                        let block = Uuid::now_v7();
                        let name = file.name.clone();
                        let made = files::import_stored(
                            block,
                            (file.name, file.stored),
                            kind,
                            parent,
                            created_by,
                            answering.wanted(),
                        );
                        return be_host_stack::spawn_request(async move {
                            let made = made.await.map(|block_type| (block, block_type));
                            answering.imported(imported(made, name));
                        });
                    }
                    let name = std::path::Path::new(&file.name).file_stem();
                    let name = name.unwrap_or_default().to_string_lossy().into_owned();
                    let made = files::import_block_file(
                        file.stored,
                        parent,
                        created_by,
                        answering.wanted(),
                    );
                    be_host_stack::spawn_request(async move {
                        answering.imported(imported(made.await, name));
                    });
                };
                host.pick_file(
                    instance,
                    files.unwrap_or_default(),
                    Box::new(move || aborted.aborted()),
                    Box::new(pick),
                );
            }
            Call::CutBlocks {
                reply,
                blocks,
                holder,
            } => {
                self.services.answers.push(reply.answer(&()));
                // None, where it may not be changed: a paste moves neither these nor what was cut
                // before them.
                let blocks = match be_host_stack::may_fill(holder) {
                    true => blocks,
                    false => Vec::new(),
                };
                crate::cuts::record(blocks, holder);
            }
            Call::StepChanges {
                reply,
                changes,
                undone,
            } => {
                let answering = self.answering(instance, reply);
                let event = ServedEvent::Changes(Changes::Step {
                    changes,
                    undone,
                    reply: Box::new(move |stepped| answering.send(stepped)),
                });
                host.emit(&self.app_id, instance, event);
            }
            Call::ChangesMade { reply, changes } => {
                let answering = self.answering(instance, reply);
                let event = ServedEvent::Changes(Changes::Made {
                    changes,
                    reply: Box::new(move |made| answering.send(made)),
                });
                host.emit(&self.app_id, instance, event);
            }
            Call::PasteBlocks {
                reply,
                blocks,
                parent,
                moves,
            } => {
                if let Some(unread) = blocks.iter().copied().find_map(unread) {
                    return self.answer_now(reply, Err(unread));
                }
                let resolved = be_host_stack::app_graph::parent_of(parent);
                let parent = resolved.unwrap_or(be_block_graph::BlockParent::Detached);
                // Offline, a folder this device never read cannot take a block (its content
                // says what it holds): the paste falls back to placing, which the host refuses
                // with a notice.
                let editable = resolved.is_some()
                    && !parent.block().is_some_and(|parent| {
                        !be_host_stack::may_fill(parent) || be_host_stack::out_of_reach(parent)
                    });
                let mut pasted = Vec::new();
                for block in blocks {
                    // One that cannot take it leaves it cut.
                    let holder = editable.then(|| crate::cuts::take(block)).flatten();
                    let Some(node) =
                        be_host_stack::node(block).filter(|node| node.access.can_view())
                    else {
                        continue;
                    };
                    let from_parent = holder.is_some_and(|holder| {
                        node.parent == Some(be_block_graph::BlockParent::Block(holder))
                    });
                    let moved = from_parent
                        && node.access.can_edit()
                        && parent != be_block_graph::BlockParent::Detached
                        && parent.block() != Some(block);
                    if moved && !moves {
                        be_host_stack::set_parent(block, parent);
                    }
                    // A cut reference is moved by the editor, which knows how
                    // its holder keeps it, and only while the holder still
                    // keeps it and may be changed; otherwise the paste links.
                    let cut_from = holder
                        .filter(|holder| match from_parent {
                            true => moved,
                            false => keeps_reference(*holder, block),
                        })
                        .map(|holder| self.local(instance, holder));
                    pasted.push(PastedBlock {
                        block_id: self.local(instance, block),
                        block_type: node.content_type,
                        moved,
                        cut_from,
                    });
                }
                self.answer_now(reply, Ok(pasted));
            }
            Call::CopyBlocks {
                reply,
                source,
                parent,
            } => {
                let Some(parent) = be_host_stack::app_graph::parent_of(parent) else {
                    return self.answer_now(reply, Err(Failure::Denied));
                };
                if (parent.block()).is_some_and(|parent| !be_host_stack::may_fill(parent)) {
                    return self.answer_now(reply, Err(Failure::Denied));
                }
                if let Some(refused) = refused(source) {
                    return self.answer_now(reply, Err(refused));
                }
                let answering = self.answering(instance, reply);
                let created_by = self.created_by();
                let made = files::import_copy(source, parent, created_by, answering.wanted());
                be_host_stack::spawn_request(async move {
                    answering.imported(made.await.map(|(block, block_type)| {
                        Some(ImportedBlock {
                            block_id: block,
                            block_type,
                            name: None,
                        })
                    }));
                });
            }
            Call::CountGaining {
                reply,
                blocks,
                place,
            } => {
                if be_host_stack::gains_nobody(&blocks, place) {
                    return self.answer_now(reply, Ok(0));
                }
                let counted = be_host_stack::calls::count_gaining(blocks, place);
                self.answering(instance, reply).send_once(counted);
            }
            Call::ListAccess { reply, block } => {
                let answering = self.answering(instance, reply);
                let levels = be_host_stack::node(block)
                    .map(|node| be_host_stack::apps::offered_levels(node.content_type))
                    .unwrap_or_default();
                let listed = be_host_stack::calls::list_access(block);
                be_host_stack::spawn_request(async move {
                    let listed = listed.await;
                    answering.listed(be_host_stack::app_graph::grants_of(listed, levels));
                });
            }
            Call::SetAccess {
                reply,
                block,
                account,
                access,
            } => {
                let answering = self.answering(instance, reply);
                let (block, access) = (block, be_host_stack::app_graph::access_of(access));
                // An app without `sharing` gets here only to open a block it made: that waits
                // for the server to take the create, so a block it named that the server
                // already holds, unseen here, is never opened.
                if !self.sharing {
                    let created_by = self.created_by();
                    match made_state(block, &created_by) {
                        Made::Taken => {}
                        Made::Waiting => {
                            self.services.openings.push(Opening {
                                block,
                                access,
                                created_by,
                                answering,
                            });
                            return;
                        }
                        Made::Lost => return answering.send(Err(Failure::Denied)),
                    }
                }
                answering.send_once(be_host_stack::calls::set_access(block, account, access));
            }
            Call::TransferOwnership {
                reply,
                block,
                account,
            } => {
                self.answering(instance, reply)
                    .send_once(be_host_stack::calls::transfer_ownership(block, account));
            }
            Call::AcceptOwnership { reply, block } => {
                self.answering(instance, reply)
                    .send_once(be_host_stack::calls::accept_ownership(block));
            }
            Call::SetMute { reply, block, mode } => {
                let mode = be_host_stack::app_graph::mute_of(mode);
                self.answering(instance, reply)
                    .send_once(be_host_stack::calls::set_mute(block, mode));
            }
            Call::SetPhoneLayout { reply, on } => {
                let answering = self.answering(instance, reply);
                match self.is_shell(instance) {
                    true => {
                        self.phone_layout = on;
                        answering.send(Ok(()));
                    }
                    false => answering
                        .send_or_fail(Err("Only the shell says how the host lays out.".to_owned())),
                }
            }
            Call::SetPushDevice { reply, on } => {
                let answering = self.answering(instance, reply);
                host.set_push_device(
                    instance,
                    on,
                    Box::new(move |set| answering.send_or_fail(set)),
                );
            }
            Call::KeepStorage { reply, ask } => {
                let answering = self.answering(instance, reply);
                host.keep_storage(
                    instance,
                    ask,
                    Box::new(move |kept| answering.send_or_fail(kept)),
                );
            }
            Call::MakeContactLink {
                reply,
                block,
                access,
            } => {
                let offer = (block, be_host_stack::app_graph::access_of(access));
                let made = be_host_stack::calls::make_contact_link(Some(offer));
                self.answering(instance, reply)
                    .send_once(made.map_ok(SecretText::from));
            }
            Call::ListShareLinks { reply, block } => {
                let listed = be_host_stack::calls::list_share_links(block);
                self.answering(instance, reply)
                    .send_once(listed.map_ok(|links| {
                        links
                            .into_iter()
                            .map(|(row, url)| be_sdk_api::ShareLink {
                                id: row.id.to_string(),
                                access: be_host_stack::app_graph::level_of(row.access),
                                admits: be_host_stack::app_graph::admits_of(row.admits),
                                url: url.into(),
                                maker: row.maker,
                                maker_name: row.maker_name,
                                opened_by: row.opened_by.map(|_| row.opened_by_name),
                            })
                            .collect::<Vec<_>>()
                    }));
            }
            Call::MakeShareLink {
                reply,
                block,
                access,
                admits,
            } => {
                let made = be_host_stack::calls::make_share_link(
                    block,
                    be_host_stack::app_graph::access_of(access),
                    be_host_stack::app_graph::link_admits(admits),
                );
                self.answering(instance, reply)
                    .send_once(made.map_ok(SecretText::from));
            }
            Call::RevokeShareLink { reply, block, link } => {
                let answering = self.answering(instance, reply);
                match Uuid::parse_str(&link) {
                    Ok(link) => {
                        answering.send_once(be_host_stack::calls::revoke_share_link(block, link))
                    }
                    Err(_) => answering.send_or_fail(Err("That is not a share link.".to_owned())),
                }
            }
            Call::CreateBlockAgent { reply, block, name } => {
                let made = be_host_stack::calls::create_agent(name, Some(block));
                self.answering(instance, reply)
                    .send_once(made.map_ok(|(agent, credentials)| {
                        BlockAgent {
                            agent,
                            credentials: credentials
                                .bundle(false)
                                .as_str()
                                .unwrap_or_default()
                                .to_owned()
                                .into(),
                        }
                    }));
            }
            Call::RotateAgentToken { reply, agent } => {
                let rotated = be_host_stack::calls::rotate_agent_token(agent);
                self.answering(instance, reply)
                    .send_once(rotated.map_ok(SecretText::from));
            }
            Call::RemoveAgent { reply, agent } => {
                self.answering(instance, reply)
                    .send_once(be_host_stack::calls::remove_block_agent(agent));
            }
            Call::TerminalHostBinary { reply, arch } => {
                let answering = self.answering(instance, reply);
                be_host_stack::terminal_host::binary(arch, move |answer| {
                    answering.send_or_fail(answer)
                });
            }
            Call::TerminalHostBuild { reply } => {
                let answering = self.answering(instance, reply);
                answering.send_or_fail(be_host_stack::terminal_host::build_info());
            }
            Call::ListData { reply } => {
                let answering = self.answering(instance, reply);
                host.read_data(
                    &self.app_id,
                    instance,
                    None,
                    Box::new(move |index| {
                        answering.send_or_fail(index.and_then(|index| {
                            serde_json::from_slice(&index)
                                .map_err(|error| format!("the data index is {error}"))
                        }));
                    }),
                );
            }
            Call::ReadData { reply, path } => {
                let answering = self.answering(instance, reply);
                host.read_data(
                    &self.app_id,
                    instance,
                    Some(path),
                    Box::new(move |body| answering.send_or_fail(body)),
                );
            }
            Call::LookUp { reply, text } => {
                let answering = self.answering(instance, reply);
                host.look_up(
                    &self.app_id,
                    text,
                    Box::new(move |said| answering.send_or_fail(said)),
                );
            }
        }
    }

    pub fn withdraw(&mut self, op: OpId) {
        if self.fetch_ended(op) || self.preview_ended(op) {
            return;
        }
        let Some(work) = self.services.serving.remove(&op) else {
            return;
        };
        work.aborted.abort();
    }

    pub fn withdraw_all(&mut self, instance: EditorInstanceId) {
        let ops: Vec<OpId> = self
            .services
            .serving
            .iter()
            .filter(|(_, work)| work.instance == instance)
            .map(|(op, _)| *op)
            .collect();
        for op in ops {
            self.withdraw(op);
        }
        self.services.pasted.remove(&instance);
        // An instance that stops waits on no opening.
        self.services
            .openings
            .retain(|opening| opening.answering.instance != instance);
        self.forget_fetches(Some(instance));
    }

    /// What it answered since it was last asked. Deliver its mail first (`ServingMail`).
    pub fn take_answers(&mut self) -> Vec<(OpId, Outcome)> {
        std::mem::take(&mut self.services.answers)
    }
}

impl Serving {
    fn scoped(
        &self,
        instance: EditorInstanceId,
        inward: bool,
        ids: &mut dyn FnMut(&mut Visit<'_>),
    ) {
        let scope = self.blocks.get(&instance).and_then(|entry| {
            let block = entry.role.block()?.id;
            let source = revisions::source(block).unwrap_or(block);
            be_host_stack::with_graph(|graph| graph.scope_of(source)).flatten()
        });
        let Some(scope) = scope else {
            return;
        };
        be_host_stack::with_graph(|graph| {
            ids(&mut |id| {
                *id = match inward {
                    true => graph.to_real(scope, *id, BlockIdRole::Existing),
                    false => graph.to_local(scope, *id),
                };
            });
        });
    }

    pub fn local(&self, instance: EditorInstanceId, mut id: Uuid) -> Uuid {
        self.scoped(instance, false, &mut |visit| visit(&mut id));
        id
    }

    pub(super) fn service_answered(&mut self, delivered: Delivered) {
        let live = delivered.epoch == self.epoch
            && self.blocks.contains_key(&delivered.instance)
            && self
                .services
                .serving
                .get(&delivered.op)
                .is_some_and(|work| work.instance == delivered.instance);
        if live {
            self.services.serving.remove(&delivered.op);
        }
        let instance = delivered.instance;
        let outcome = match delivered.answer {
            Answer::Done(outcome) => outcome,
            Answer::Previewed(previewed) => {
                let held = self
                    .blocks
                    .get_mut(&instance)
                    .and_then(|entry| entry.revision_previews.get_mut(&delivered.op))
                    .filter(|_| live);
                let Some(held) = held else {
                    if let Ok(preview) = previewed {
                        revisions::release(preview);
                    }
                    return;
                };
                held.opened = Some(previewed.clone());
                let Some(asked) = held.asked.take() else {
                    return;
                };
                let previewed = previewed.map(|preview| self.local(instance, preview));
                self.services.answers.push(asked.answer(&previewed));
                return;
            }
            Answer::Imported(imported) => {
                let imported = imported.map(|imported| {
                    imported.map(|imported| ImportedBlock {
                        block_id: self.local(instance, imported.block_id),
                        ..imported
                    })
                });
                Outcome::returned(&imported)
            }
            Answer::Listed(listed) => {
                let listed = listed.map(|mut listed| {
                    listed.visit_block_ids(&mut |_, id| *id = self.local(instance, *id));
                    listed
                });
                Outcome::returned(&listed)
            }
        };
        if live {
            self.services.answers.push((delivered.op, outcome));
        }
    }
}

/// Whether `holder` still refers to `block`, and may be changed.
fn keeps_reference(holder: Uuid, block: Uuid) -> bool {
    editable(holder)
        && be_host_stack::node(holder).is_some_and(|holder| {
            holder.parent != Some(be_block_graph::BlockParent::Detached)
                && holder.refers_to(block) == Some(true)
        })
}
