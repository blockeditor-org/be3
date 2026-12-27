use std::collections::BTreeSet;

use be_sdk_api::BlockCommand;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::blocks::BlockHistory;
use be_sdk_api::blocks::BlockValue;
use be_sdk_api::blocks::OpenRequest;
use be_sdk_api::blocks::embed::Call;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_app_host::{
    blocks::{self, BlockStore, Created, CreatedOfFile, EditorBlocks, Reply, Subject, Written},
    editor_wire::EditorWire,
};
use be_sdk_beui::FromEditor;
use uuid::Uuid;

use crate::ContentStore;

pub(crate) enum Sent {
    Open(OpenRequest),
    Command(Uuid, BlockCommand),
    Define(Uuid, Uuid, Option<Vec<u8>>),
    Frame(Uuid, FromEditor),
}

/// The editor's block calls, answered from the test's `ContentStore` by the library's dispatcher
/// (`be_sdk_app_host::blocks`) through the editor's wire, which holds its watches' `next`s, its
/// replicas' streams and its sends (`EditorWire`).
pub(crate) struct Link {
    instance: EditorInstanceId,
    held: EditorBlocks,
    /// The latest value the test set of each subject it sets, which a watch opened later starts
    /// with.
    values: Vec<(Subject, BlockValue)>,
    pub(crate) sent: Vec<Sent>,
}

/// The `Link` with what its calls reach: the store, and the account the editor's host is signed
/// in to, which the blocks it makes are by: `None` where no call is dispatched (`ended`,
/// `answers`), which refuses one that makes a block.
struct Linked<'a> {
    link: &'a mut Link,
    store: &'a ContentStore,
    author: Option<Uuid>,
}

impl BlockStore for Linked<'_> {
    fn held(&mut self, instance: EditorInstanceId) -> Option<&mut EditorBlocks> {
        (instance == self.link.instance).then_some(&mut self.link.held)
    }

    fn holder(&self, op: OpId) -> Option<EditorInstanceId> {
        self.link.held.holds(op).then_some(self.link.instance)
    }

    fn may_edit(&self, instance: EditorInstanceId, block: Uuid) -> bool {
        self.store.may_edit(instance, block)
    }

    fn lists(&self, block: Uuid) -> bool {
        self.store.block(block).is_some()
    }

    fn open_block(&mut self, _: EditorInstanceId, request: OpenRequest) -> Result<bool, OpError> {
        self.link.sent.push(Sent::Open(request));
        Ok(true)
    }

    fn act(
        &mut self,
        _: EditorInstanceId,
        block: Uuid,
        command: BlockCommand,
    ) -> Result<bool, OpError> {
        match command {
            BlockCommand::SetParent(parent) => self.store.set_parent(block, parent),
            BlockCommand::Define { key, value, .. } => {
                let key = Uuid::from_bytes(key);
                self.store.define(block, key, value.clone());
                self.link.sent.push(Sent::Define(block, key, value));
            }
            command => {
                self.store.command(block, &command);
                self.link.sent.push(Sent::Command(block, command));
            }
        }
        Ok(true)
    }

    fn create_block(&mut self, _: EditorInstanceId, created: Created) -> Result<bool, OpError> {
        let author = self.author.ok_or(OpError::Denied)?;
        self.store.create_block(
            created.block.into_bytes(),
            created.block_type.into_bytes(),
            created.parent,
            created.defined,
            created.content,
            created.owner_only,
            author,
        );
        Ok(true)
    }

    /// No type module runs here to say which type takes the file: the block is made named after
    /// it, with no type and no content, which a test reads as made of the file
    /// (`Store::created`).
    fn create_block_of_file(
        &mut self,
        _: EditorInstanceId,
        created: CreatedOfFile,
    ) -> Result<bool, OpError> {
        let author = self.author.ok_or(OpError::Denied)?;
        self.store.create_block(
            created.block.into_bytes(),
            Uuid::nil().into_bytes(),
            created.parent,
            be_sdk_beui::be_block_content::BlockMetadata::named(&created.name)
                .defined
                .iter()
                .map(|(key, value)| (key.into_bytes(), value.clone()))
                .collect(),
            None,
            false,
            author,
        );
        Ok(true)
    }

    fn write_content(&mut self, _: EditorInstanceId, written: Written) -> Result<bool, OpError> {
        self.store.seed_content(
            written.block,
            written.content_type,
            written.content,
            written.replace,
        );
        Ok(true)
    }

    fn replica_opened(
        &mut self,
        instance: EditorInstanceId,
        _: OpId,
        block: Uuid,
        _: Uuid,
    ) -> bool {
        self.store.watch_content(instance, block, true);
        true
    }

    fn replica_sent(&mut self, instance: EditorInstanceId, block: Uuid, frame: &[u8]) -> bool {
        let Some(message) = FromEditor::decode(frame) else {
            return false;
        };
        self.store.editor_sent(block, instance, message.clone());
        self.link.sent.push(Sent::Frame(block, message));
        true
    }

    fn replica_resumed(&mut self, instance: EditorInstanceId, _: OpId, block: Uuid, _: Uuid) {
        self.store.resume_content(instance, block);
    }

    fn replica_ended(&mut self, instance: EditorInstanceId, block: Uuid) {
        self.store.watch_content(instance, block, false);
    }

    fn watch_opened(&mut self, _: EditorInstanceId, _: OpId, subject: Subject) -> bool {
        if let Some((_, value)) = self.link.values.iter().find(|(set, _)| *set == subject) {
            self.link.held.offer(subject, value);
        } else if let Subject::History(_) = subject {
            // The host answers for any block, one with nothing to undo too.
            let nothing = BlockValue::History(history(Default::default()));
            self.link.held.offer(subject, &nothing);
        }
        true
    }
}

impl Link {
    pub(crate) fn new(instance: EditorInstanceId) -> Self {
        Self {
            instance,
            held: EditorBlocks::default(),
            values: Vec::new(),
            sent: Vec::new(),
        }
    }

    fn linked<'a>(&'a mut self, store: &'a ContentStore, author: Option<Uuid>) -> Linked<'a> {
        Linked {
            link: self,
            store,
            author,
        }
    }

    fn watch_store(&self, store: &ContentStore) {
        let subjects = || self.held.watching();
        store.watch_heads(
            self.instance,
            subjects()
                .filter_map(|subject| match subject {
                    Subject::Head(block) => Some(block),
                    _ => None,
                })
                .collect::<BTreeSet<_>>(),
        );
        let queries = |of: fn(Subject) -> Option<be_sdk_api::BlockQuery>| -> Vec<_> {
            let queries: BTreeSet<_> = subjects()
                .filter_map(of)
                .map(be_sdk_beui::BlockQuery::decode)
                .collect();
            queries.into_iter().collect()
        };
        store.watch_queries(
            self.instance,
            queries(|subject| match subject {
                Subject::Blocks(query) => Some(query),
                _ => None,
            }),
        );
        store.watch_sizes(
            self.instance,
            queries(|subject| match subject {
                Subject::Sizes(query) => Some(query),
                _ => None,
            }),
        );
    }

    /// `author` is the account the editor's host is signed in to, which the blocks it makes
    /// are by. Each call is answered at once, as be-host's runtime answers it.
    pub(crate) fn call(
        &mut self,
        call: Call,
        store: &ContentStore,
        wire: &mut EditorWire,
        author: Uuid,
    ) {
        let instance = self.instance;
        match blocks::call(&mut self.linked(store, Some(author)), instance, call).reply {
            Some(Reply::Answer(op, outcome)) => wire.answer(op, outcome),
            Some(Reply::Accepted(op)) => wire.accepted(op),
            None => {}
        }
    }

    /// A watch or replica the editor dropped, which its wire has answered.
    pub(crate) fn ended(&mut self, op: OpId, store: &ContentStore) {
        blocks::ended(&mut self.linked(store, None), op);
    }

    pub(crate) fn offer_history(&mut self, block: Uuid, history: &BlockHistory) {
        self.set(Subject::History(block), BlockValue::History(*history));
    }

    pub(crate) fn offer_artifact(&mut self, block: Uuid, state: Option<be_sdk_api::ArtifactState>) {
        self.set(Subject::Artifact(block), BlockValue::Artifact(state));
    }

    pub(crate) fn offer_version(&mut self, status: &be_sdk_api::VersionStatus) {
        self.set(Subject::Version, BlockValue::Version(status.clone()));
    }

    pub(crate) fn offer_members(
        &mut self,
        members: Result<Vec<be_sdk_api::BlockMember>, be_sdk_api::Failure>,
    ) {
        self.set(Subject::Members, BlockValue::Members(members));
    }

    fn set(&mut self, subject: Subject, value: BlockValue) {
        self.held.offer(subject, &value);
        self.values.retain(|(set, _)| *set != subject);
        self.values.push((subject, value));
    }

    /// Each watch the editor holds open, by its op, with what it watches.
    #[cfg(test)]
    pub(crate) fn watching(&self) -> Vec<(OpId, Subject)> {
        self.held.watches().collect()
    }

    /// Relays what the store has for the editor's replicas, and answers each watch the editor
    /// waits on that has a new value.
    pub(crate) fn answer(&mut self, store: &ContentStore, wire: &mut EditorWire) {
        self.watch_store(store);
        let held = &self.held;
        let outgoing = store.outgoing(self.instance, |block, frame| {
            held.replica(block).is_none_or(|op| wire.relay(op, frame))
        });
        for (block, head) in outgoing.heads {
            self.held.offer(
                Subject::Head(block),
                &BlockValue::Head(head.map_err(be_sdk_api::Failure::Failed)),
            );
        }
        for (query, listed) in outgoing.listings {
            self.held.offer(
                Subject::Blocks(query.encode()),
                &BlockValue::Blocks(Ok(listed)),
            );
        }
        for (query, sizes) in outgoing.sizes {
            self.held.offer(
                Subject::Sizes(query.encode()),
                &BlockValue::Sizes(Ok(sizes)),
            );
        }
        let waiting = wire.waiting();
        for (op, value) in blocks::answers(&mut self.linked(store, None), &waiting) {
            wire.answer_watch(op, value);
        }
    }
}

pub(crate) fn history(history: be_sdk_beui::BlockHistory) -> BlockHistory {
    BlockHistory {
        head: history.head,
        can_undo: history.can_undo,
        can_redo: history.can_redo,
        restarted_at: history.restarted_at,
        lost_edits: history.lost_edits,
    }
}
