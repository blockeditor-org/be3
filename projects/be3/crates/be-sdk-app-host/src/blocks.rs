//! The host side of `be3:blocks`: what an editor watches (`Subject`), the watches and replicas it
//! holds (`EditorBlocks`), and the dispatcher (`call`, `ended`, `answers`) that answers its calls over a
//! `BlockStore`. A host keeps its content, its scope and its permissions in its store; the
//! dispatcher keeps the protocol: which call is which, a watch's latest value and what it was last
//! answered, and which replica a frame is sent to. The wire holds each watch's `next` and each
//! replica's stream (`crate::editor_wire::EditorWire`).

use std::collections::BTreeMap;

use be_sdk_api::BlockCommand;
use be_sdk_api::BlockLocation;
use be_sdk_api::BlockQuery;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::MetadataEntries;
use be_sdk_api::SearchResults;
use be_sdk_api::VersionCommand;
use be_sdk_api::blocks::BlockSubject;
use be_sdk_api::blocks::BlockValue;
use be_sdk_api::blocks::OpenRequest;
use be_sdk_api::blocks::ShowRequest;
use be_sdk_api::blocks::embed::Call;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::Outcome;
use be_sdk_api::ops::encode;
use uuid::Uuid;

/// What a block watch follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Subject {
    Blocks(BlockQuery),
    /// The sizes of the blocks a query lists.
    Sizes(BlockQuery),
    History(Uuid),
    Head(Uuid),
    Artifact(Uuid),
    Version,
    /// The accounts that may view the editor's own block, named (`block-subject.members`).
    Members,
    /// The blocks, histories and panels the host asks the editor to show, a queue the store
    /// hands over when the watch waits (`BlockStore::take_shows`).
    Shows,
    /// A full-text search, named by its watch: the store holds what it asks
    /// (`BlockStore::search_opened`).
    Search(OpId),
}

impl From<BlockSubject> for Subject {
    fn from(subject: BlockSubject) -> Self {
        match subject {
            BlockSubject::Blocks(query) => Self::Blocks(query),
            BlockSubject::Sizes(query) => Self::Sizes(query),
            BlockSubject::History(block) => Self::History(Uuid::from_bytes(block)),
            BlockSubject::Head(block) => Self::Head(Uuid::from_bytes(block)),
            BlockSubject::Artifact(block) => Self::Artifact(Uuid::from_bytes(block)),
            BlockSubject::Version => Self::Version,
            BlockSubject::Members => Self::Members,
        }
    }
}

impl Subject {
    /// Whether `value` is of this subject's variant.
    pub fn answered_by(self, value: &BlockValue) -> bool {
        matches!(
            (self, value),
            (Self::Blocks(_), BlockValue::Blocks(_) | BlockValue::Waiting)
                | (Self::Sizes(_), BlockValue::Sizes(_) | BlockValue::Waiting)
                | (Self::History(_), BlockValue::History(_))
                | (Self::Head(_), BlockValue::Head(_))
                | (Self::Artifact(_), BlockValue::Artifact(_))
                | (Self::Version, BlockValue::Version(_))
                | (Self::Members, BlockValue::Members(_))
        )
    }
}

struct Watch {
    subject: Subject,
    /// What the editor was last answered, which an offer of the same value does not repeat.
    answered: Option<Vec<u8>>,
    /// A value it has not been answered yet, until it waits for the next.
    latest: Option<Vec<u8>>,
    /// Whether the last value offered says that it failed.
    failed: bool,
}

impl Watch {
    fn offer(&mut self, bytes: &[u8], failed: bool) {
        self.failed = failed;
        self.latest = (self.answered.as_deref() != Some(bytes)).then(|| bytes.to_vec());
    }

    fn take(&mut self) -> Option<Vec<u8>> {
        let bytes = self.latest.take()?;
        self.answered = Some(bytes.clone());
        Some(bytes)
    }
}

/// The block watches and replicas one editor holds open, by op. Only the dispatcher adds to or
/// removes from it; a store offers its watches values.
#[derive(Default)]
pub struct EditorBlocks {
    watches: BTreeMap<OpId, Watch>,
    /// Each replica's block and content type.
    replicas: BTreeMap<OpId, (Uuid, Uuid)>,
}

impl EditorBlocks {
    pub fn watching(&self) -> impl Iterator<Item = Subject> + '_ {
        self.watches.values().map(|watch| watch.subject)
    }

    /// Each watch, by its op, with what it follows.
    pub fn watches(&self) -> impl Iterator<Item = (OpId, Subject)> + '_ {
        self.watches.iter().map(|(op, watch)| (*op, watch.subject))
    }

    /// Offers the watches of `subject` its latest value, a `BlockValue` of the variant of the
    /// same name. A watch already answered that value is not answered it again.
    pub fn offer(&mut self, subject: Subject, value: &BlockValue) {
        debug_assert!(subject.answered_by(value), "{subject:?} offered {value:?}");
        let failed = matches!(
            value,
            BlockValue::Blocks(Err(_)) | BlockValue::Sizes(Err(_))
        );
        self.offer_encoded(subject, value, failed);
    }

    /// Tells the watches of `subject` that were offered a failure that it is asked for again.
    pub fn offer_waiting(&mut self, subject: Subject) {
        let failed = |watch: &Watch| watch.subject == subject && watch.failed;
        if self.watches.values().any(failed) {
            self.offer(subject, &BlockValue::Waiting);
        }
    }

    /// Offers the search watch `op` its latest results.
    pub fn offer_search(&mut self, op: OpId, results: &SearchResults) {
        self.offer_encoded(Subject::Search(op), results, false);
    }

    fn offer_encoded<T: be_wasm_schema::Encode>(
        &mut self,
        subject: Subject,
        value: &T,
        failed: bool,
    ) {
        let bytes = encode(value);
        for watch in self.watches.values_mut() {
            if watch.subject == subject {
                watch.offer(&bytes, failed);
            }
        }
    }

    /// Whether `op` is a watch or replica it holds.
    pub fn holds(&self, op: OpId) -> bool {
        self.watches.contains_key(&op) || self.replicas.contains_key(&op)
    }

    /// The replica frames for `block` are relayed to: the latest it opened. A host holds one
    /// participant per editor and block, so an earlier replica of the same block hears nothing
    /// until the later ones end, and is then brought up to date (`BlockStore::replica_resumed`).
    pub fn replica(&self, block: Uuid) -> Option<OpId> {
        self.replicas
            .iter()
            .rev()
            .find(|(_, (held, _))| *held == block)
            .map(|(op, _)| *op)
    }

    /// Forgets every watch and replica, as an app that restarts holds none.
    pub fn clear(&mut self) {
        self.watches.clear();
        self.replicas.clear();
    }
}

/// A block an editor makes (`blocks.create-block`).
pub struct Created {
    pub block: Uuid,
    pub block_type: Uuid,
    pub parent: BlockLocation,
    pub defined: MetadataEntries,
    pub content: Option<be_lib_parts::WrittenContent>,
    pub owner_only: bool,
}

/// A block an editor makes of a file the host stored for it (`blocks.create-block-of-file`),
/// whose type the host's types decide.
pub struct CreatedOfFile {
    pub block: Uuid,
    pub parent: BlockLocation,
    pub name: String,
    /// The file's part, as be-sdk-api's `StoredFile.stored` names it.
    pub stored: Vec<u8>,
}

/// Content an editor writes to a block (`blocks.write-content`).
pub struct Written {
    pub block: Uuid,
    pub content_type: Uuid,
    pub content: be_lib_parts::WrittenContent,
    pub replace: bool,
}

/// What a host's blocks are to the dispatcher. Each call that changes something returns whether
/// it changed what the host shows (`Ok(true)`), or the error the editor is answered.
pub trait BlockStore {
    /// What `instance` holds, or `None` for an instance the store does not know, whose calls go
    /// unanswered here. The store keeps it where it likes, but only the dispatcher adds watches
    /// and replicas to it or removes them.
    fn held(&mut self, instance: EditorInstanceId) -> Option<&mut EditorBlocks>;

    /// The instance holding the watch or replica `op`: the one whose `held` has it. The store
    /// may answer from a map of its own, kept as the dispatcher opens and ends them.
    fn holder(&self, op: OpId) -> Option<EditorInstanceId>;

    /// The host's policy before a call is dispatched: it may translate the block ids the call
    /// carries, or refuse it.
    fn admit(&mut self, _instance: EditorInstanceId, _call: &mut Call) -> Result<(), OpError> {
        Ok(())
    }

    /// Whether the account may edit `block`, as `instance` reaches it.
    fn may_edit(&self, instance: EditorInstanceId, block: Uuid) -> bool;

    /// Whether the account may put a block at `parent`.
    fn may_place_in(&self, instance: EditorInstanceId, parent: BlockLocation) -> bool {
        match parent {
            BlockLocation::Block(block) => self.may_edit(instance, Uuid::from_bytes(block)),
            _ => true,
        }
    }

    /// Whether `block` is one the host lists already.
    fn lists(&self, block: Uuid) -> bool;

    fn open_block(
        &mut self,
        instance: EditorInstanceId,
        request: OpenRequest,
    ) -> Result<bool, OpError>;

    fn act(
        &mut self,
        instance: EditorInstanceId,
        block: Uuid,
        command: BlockCommand,
    ) -> Result<bool, OpError>;

    fn create_block(
        &mut self,
        instance: EditorInstanceId,
        created: Created,
    ) -> Result<bool, OpError>;

    fn create_block_of_file(
        &mut self,
        instance: EditorInstanceId,
        created: CreatedOfFile,
    ) -> Result<bool, OpError>;

    fn write_content(
        &mut self,
        instance: EditorInstanceId,
        written: Written,
    ) -> Result<bool, OpError>;

    /// `instance` opened the replica `op` of `block`'s content, `content_type`.
    fn replica_opened(
        &mut self,
        instance: EditorInstanceId,
        op: OpId,
        block: Uuid,
        content_type: Uuid,
    ) -> bool;

    /// A frame `instance` sent its replica of `block`.
    fn replica_sent(&mut self, instance: EditorInstanceId, block: Uuid, frame: &[u8]) -> bool;

    /// The latest replica of `block` ended while `instance` holds the earlier `op`, of
    /// `content_type`, which heard nothing since that one opened. The store drops what it queued
    /// for the replica that ended and starts `op` afresh: a snapshot, then what follows it.
    fn replica_resumed(
        &mut self,
        instance: EditorInstanceId,
        op: OpId,
        block: Uuid,
        content_type: Uuid,
    );

    /// `instance` holds no replica of `block` any more.
    fn replica_ended(&mut self, instance: EditorInstanceId, block: Uuid);

    /// `instance` opened the watch `op` of `subject`, which is in its `EditorBlocks` already.
    fn watch_opened(&mut self, instance: EditorInstanceId, op: OpId, subject: Subject) -> bool;

    /// `instance` opened the search watch `op`, of `text` within `within` or everywhere.
    fn search_opened(
        &mut self,
        instance: EditorInstanceId,
        op: OpId,
        _text: String,
        _within: Option<Uuid>,
    ) -> bool {
        self.watch_opened(instance, op, Subject::Search(op))
    }

    /// `instance` dropped a watch of `subject`, which is gone from its `EditorBlocks`.
    fn watch_ended(&mut self, _instance: EditorInstanceId, _subject: Subject) {}

    /// What the host asks `instance` to show since its shows watch was last answered.
    fn take_shows(&mut self, _instance: EditorInstanceId) -> Vec<ShowRequest> {
        Vec::new()
    }
}

/// How a call is answered at once.
#[derive(Debug, PartialEq)]
pub enum Reply {
    Answer(OpId, Outcome),
    /// A frame sent to a replica, taken in (`EditorWire::accepted`).
    Accepted(OpId),
}

#[derive(Debug, Default, PartialEq)]
pub struct Dispatched {
    pub reply: Option<Reply>,
    /// Whether it changed what the host shows.
    pub changed: bool,
}

/// Whether the account's access to the blocks `call` changes lets it, for every host alike: a
/// store refuses in its own methods only what else its policy does.
fn may(store: &impl BlockStore, instance: EditorInstanceId, call: &Call) -> bool {
    let edits = |block: &[u8; 16]| store.may_edit(instance, Uuid::from_bytes(*block));
    match call {
        Call::Act { block, command, .. } => match command {
            BlockCommand::SetParent(parent) => {
                edits(block) && store.may_place_in(instance, *parent)
            }
            BlockCommand::Version(VersionCommand::Adopt { block_id }) => {
                edits(block) && edits(block_id)
            }
            BlockCommand::Undo
            | BlockCommand::Redo
            | BlockCommand::Define { .. }
            | BlockCommand::Version(_) => edits(block),
            _ => true,
        },
        Call::CreateBlock { block, parent, .. } | Call::CreateBlockOfFile { block, parent, .. } => {
            !store.lists(Uuid::from_bytes(*block)) && store.may_place_in(instance, *parent)
        }
        // First content is for a block that has none, which nothing may list yet: only one
        // listed as less than Edit is refused.
        Call::WriteContent { block, replace, .. } => {
            edits(block) || (!replace && !store.lists(Uuid::from_bytes(*block)))
        }
        _ => true,
    }
}

/// Dispatches one `be3:blocks` call `instance` made (`EditorHeard::Blocks`) to `store`.
pub fn call(store: &mut impl BlockStore, instance: EditorInstanceId, mut call: Call) -> Dispatched {
    let admitted =
        store
            .admit(instance, &mut call)
            .and_then(|()| match may(store, instance, &call) {
                true => Ok(()),
                false => Err(OpError::Denied),
            });
    if let Err(error) = admitted {
        let (op, outcome) = call.refuse(error);
        return Dispatched {
            reply: Some(Reply::Answer(op, outcome)),
            changed: false,
        };
    }
    let done = |reply: be_sdk_api::ops::Reply<()>, result: Result<bool, OpError>| match result {
        Ok(changed) => {
            let (op, outcome) = reply.answer(&());
            Dispatched {
                reply: Some(Reply::Answer(op, outcome)),
                changed,
            }
        }
        Err(error) => Dispatched {
            reply: Some(Reply::Answer(reply.into_op(), Outcome::Err(error))),
            changed: false,
        },
    };
    let changed = |changed| Dispatched {
        reply: None,
        changed,
    };
    match call {
        Call::OpenBlock { reply, request } => done(reply, store.open_block(instance, request)),
        Call::Act {
            reply,
            block,
            command,
        } => done(reply, store.act(instance, Uuid::from_bytes(block), command)),
        Call::WriteContent {
            reply,
            block,
            content_type,
            content,
            replace,
        } => done(
            reply,
            store.write_content(
                instance,
                Written {
                    block: Uuid::from_bytes(block),
                    content_type: Uuid::from_bytes(content_type),
                    content,
                    replace,
                },
            ),
        ),
        Call::CreateBlock {
            reply,
            block,
            block_type,
            parent,
            defined,
            content,
            owner_only,
        } => done(
            reply,
            store.create_block(
                instance,
                Created {
                    block: Uuid::from_bytes(block),
                    block_type: Uuid::from_bytes(block_type),
                    parent,
                    defined,
                    content,
                    owner_only,
                },
            ),
        ),
        Call::CreateBlockOfFile {
            reply,
            block,
            parent,
            name,
            stored,
        } => done(
            reply,
            store.create_block_of_file(
                instance,
                CreatedOfFile {
                    block: Uuid::from_bytes(block),
                    parent,
                    name,
                    stored,
                },
            ),
        ),
        Call::ReplicaNew {
            resource,
            block,
            content_type,
        } => {
            let op = resource.op();
            let block = Uuid::from_bytes(block);
            let Some(held) = store.held(instance) else {
                return changed(false);
            };
            let content_type = Uuid::from_bytes(content_type);
            held.replicas.insert(op, (block, content_type));
            changed(store.replica_opened(instance, op, block, content_type))
        }
        Call::ReplicaSend { reply, this, frame } => {
            let held = store.held(instance);
            let block = held
                .as_ref()
                .and_then(|held| held.replicas.get(&this.op()).map(|(block, _)| *block));
            // The host holds one participant per editor and block, which the latest replica
            // speaks for: an earlier one may not send.
            if let Some(block) = block
                && held.is_some_and(|held| held.replica(block) != Some(this.op()))
            {
                return Dispatched {
                    reply: Some(Reply::Answer(
                        reply.into_op(),
                        Outcome::Err(OpError::Denied),
                    )),
                    changed: false,
                };
            }
            Dispatched {
                reply: Some(Reply::Accepted(reply.into_op())),
                changed: block
                    .is_some_and(|block| store.replica_sent(instance, block, &frame.bytes)),
            }
        }
        Call::BlockWatchNew { resource, subject } => {
            let subject = Subject::from(subject);
            changed(
                watch(store, instance, resource.op(), subject)
                    .is_some_and(|op| store.watch_opened(instance, op, subject)),
            )
        }
        Call::SearchWatchNew {
            resource,
            text,
            within,
        } => {
            let op = resource.op();
            changed(
                watch(store, instance, op, Subject::Search(op)).is_some_and(|op| {
                    store.search_opened(instance, op, text, within.map(Uuid::from_bytes))
                }),
            )
        }
        Call::ShowRequestsNew { resource } => changed(
            watch(store, instance, resource.op(), Subject::Shows)
                .is_some_and(|op| store.watch_opened(instance, op, Subject::Shows)),
        ),
        // The wire holds a replica's stream and each watch's `next` itself.
        call @ (Call::ReplicaFrames { .. }
        | Call::BlockWatchNext { .. }
        | Call::SearchWatchNext { .. }
        | Call::ShowRequestsNext { .. }) => {
            let (op, outcome) = call.refuse(OpError::Unsupported);
            Dispatched {
                reply: Some(Reply::Answer(op, outcome)),
                changed: false,
            }
        }
    }
}

fn watch(
    store: &mut impl BlockStore,
    instance: EditorInstanceId,
    op: OpId,
    subject: Subject,
) -> Option<OpId> {
    store.held(instance)?.watches.insert(
        op,
        Watch {
            subject,
            answered: None,
            latest: None,
            failed: false,
        },
    );
    Some(op)
}

/// Forgets the watch or replica `op` the editor dropped, which its wire has answered
/// (`EditorHeard::Ended`). Whether it was one.
pub fn ended(store: &mut impl BlockStore, op: OpId) -> bool {
    let Some(instance) = store.holder(op) else {
        return false;
    };
    let Some(held) = store.held(instance) else {
        return false;
    };
    if let Some(watch) = held.watches.remove(&op) {
        store.watch_ended(instance, watch.subject);
        return true;
    }
    let Some((block, _)) = held.replicas.remove(&op) else {
        return false;
    };
    match held.replica(block) {
        None => store.replica_ended(instance, block),
        // `op` was the latest, which the frames went to.
        Some(earlier) if earlier < op => {
            let (_, content_type) = held.replicas[&earlier];
            store.replica_resumed(instance, earlier, block, content_type);
        }
        Some(_) => {}
    }
    true
}

/// The answers to the watches in `waiting` (`EditorWire::waiting`) that have a value they were not
/// answered yet, for `EditorWire::answer_watch`.
pub fn answers(store: &mut impl BlockStore, waiting: &[OpId]) -> Vec<(OpId, Vec<u8>)> {
    let mut answers = Vec::new();
    for op in waiting {
        let Some(instance) = store.holder(*op) else {
            continue;
        };
        let Some(watch) = store
            .held(instance)
            .and_then(|held| held.watches.get_mut(op))
        else {
            continue;
        };
        if watch.subject != Subject::Shows {
            answers.extend(watch.take().map(|bytes| (*op, bytes)));
            continue;
        }
        let shows = store.take_shows(instance);
        if !shows.is_empty() {
            answers.push((*op, encode(&shows)));
        }
    }
    answers
}

#[cfg(test)]
mod tests;
