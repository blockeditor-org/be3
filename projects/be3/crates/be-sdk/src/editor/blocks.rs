use std::rc::Rc;

use be_block_content::metadata::{MAX_NAME_BYTES, name_too_long};
use be_block_content::{BlockContent, BlockMetadata, Definition};
use be_lib_parts::WrittenContent;
use be_lib_ready::{Pending, Ready};
use be_sdk_api::blocks::{BlockHistory, BlockSubject, BlockValue, OpenRequest};
use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::ops::OpError;
use be_sdk_api::{
    AccessLevel, AccessListing, ArtifactState, BlockCommand, BlockMember, BlockParent, BlockQuery,
    BlockSize, Failure, RevisionsPage, Stepped,
};
use be_sdk_ui::BlockCatalog;
use uuid::Uuid;

use super::Editor;
use crate::asked::Asked;
use crate::graph::{BlockInfo, BlockList, GraphCommand};
use crate::host::{HeadRead, RevisionPreview};
use crate::live::{Live, Subject};

/// A block to make (`Editor::create_block`).
#[derive(Clone, Debug, PartialEq)]
pub struct NewBlock {
    pub id: Uuid,
    pub block_type: Uuid,
    pub content: Option<WrittenContent>,
    pub parent: BlockParent,
    pub metadata: BlockMetadata,
    /// Only this account reads it, on any of its devices: a settings kind whose type says
    /// `KindVisibility::Owner`, made in the account's own settings.
    pub owner_only: bool,
}

impl NewBlock {
    pub fn of<C: BlockContent>(content: &C, parent: BlockParent) -> Self {
        Self::written(C::CONTENT_TYPE, Some(content.written()), parent)
    }

    /// One of the type `block_type`, holding `content`, which is written already.
    pub fn written(block_type: Uuid, content: Option<WrittenContent>, parent: BlockParent) -> Self {
        Self {
            id: Uuid::now_v7(),
            block_type,
            content,
            parent,
            metadata: BlockMetadata::default(),
            owner_only: false,
        }
    }

    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.metadata = BlockMetadata::named(name);
        self
    }
}

/// The blocks an editor reaches: what is known of them, and what it does to them.
impl Editor {
    /// The blocks `query` finds.
    pub fn blocks(&self, query: BlockQuery) -> BlockList {
        let subject = Subject::Block(BlockSubject::Blocks(query));
        self.listed(query, subject, Vec::clone)
    }

    /// The ids of the blocks `query` finds, in order: it changes as they or their order do, and
    /// not when only what is known of one does (its name), which `info` tells of that block alone.
    pub fn block_ids(&self, query: BlockQuery) -> Live<Ready<Vec<Uuid>>> {
        self.listed(query, Subject::Order(query), |blocks| {
            blocks.iter().map(|block| block.id).collect()
        })
    }

    fn listed<T: 'static>(
        &self,
        query: BlockQuery,
        subject: Subject,
        read: fn(&Vec<BlockInfo>) -> T,
    ) -> Live<Ready<T>> {
        let host = self.host();
        let held = host.graph.watch(query);
        host.waker.wake();
        let graph = Rc::clone(&host.graph);
        Live::awaited(host.told(), subject, move || graph.result(query, read)).held_by(held)
    }

    /// The size of `block`, one of those `query` lists, which the host is asked for of all of
    /// them together: none where it cannot say. It changes with every edit in the block or below
    /// it: follow it only while something shows or sorts by it.
    pub fn block_size(&self, query: BlockQuery, block: Uuid) -> Live<Ready<Option<BlockSize>>> {
        let host = self.host();
        let subject = BlockSubject::Sizes(query);
        if !host.graph.watches.holds(&subject) {
            host.waker.wake();
        }
        let held = host.graph.watches.hold(subject);
        let graph = Rc::clone(&host.graph);
        Live::awaited(host.told(), Subject::Size(query, block), move || {
            graph.size(query, block)
        })
        .held_by(held)
    }

    /// What is known of `block`, from whatever listed it: this asks for nothing.
    pub fn info(&self, block: Uuid) -> Live<Option<BlockInfo>> {
        let host = self.host();
        let graph = Rc::clone(&host.graph);
        Live::new(host.told(), Subject::Info(block), move || {
            graph.known(block)
        })
    }

    pub fn access(&self, block: Uuid) -> Live<AccessLevel> {
        let host = self.host();
        let graph = Rc::clone(&host.graph);
        Live::new(host.told(), Subject::Info(block), move || {
            graph.access(block)
        })
    }

    /// Whether an edit of `block` is taken now, as far as is known of it.
    pub fn can_edit(&self, block: Uuid) -> Live<bool> {
        let host = self.host();
        let graph = Rc::clone(&host.graph);
        Live::new(host.told(), Subject::Info(block), move || {
            graph.can_edit(block).unwrap_or_default()
        })
    }

    /// Whether the host failed to list something the editor watches, which it asks for again as
    /// `try_again` says so: read where what failed is shown, so that it offers to try again only
    /// where that helps.
    pub fn failing(&self) -> Live<bool> {
        let host = self.host();
        let graph = Rc::clone(&host.graph);
        Live::new(host.told(), Subject::Failing, move || graph.failing())
    }

    /// Makes a block that holds `content` under `parent`: `here` for one of the editor's own.
    pub fn create<C: BlockContent>(&self, content: &C, parent: BlockParent) -> Uuid {
        self.create_block(NewBlock::of(content, parent))
    }

    /// Makes `new`, and answers its id.
    pub fn create_block(&self, new: NewBlock) -> Uuid {
        let id = new.id;
        self.push(GraphCommand::Create {
            id,
            block_type: new.block_type,
            parent: new.parent,
            defined: new.metadata.defined,
            content: new.content,
            owner_only: new.owner_only,
        });
        id
    }

    /// Makes `new` and puts it in the parent it names, beside what is there, and answers its id.
    pub fn create_placed(&self, mut new: NewBlock) -> Uuid {
        let (parent, block_type) = (new.parent, new.block_type);
        if parent.block().is_none() {
            return self.create_block(new);
        }
        new.parent = BlockParent::Detached;
        let id = self.create_block(new);
        self.place_block(id, block_type, parent, false);
        id
    }

    /// Makes a block under `parent` of the type that takes `file`, a file the host stored for
    /// the editor (one dropped on it), named after it and reusing its part: the host's types
    /// say which type takes it, by its name and first bytes, so the block is known by its type
    /// only once the host lists it.
    pub fn create_of_file(&self, file: &crate::StoredFile, parent: BlockParent) -> Uuid {
        let id = Uuid::now_v7();
        self.push(GraphCommand::CreateOfFile {
            id,
            parent,
            name: file.name.clone(),
            stored: be_sdk_api::ops::encode(&file.stored),
        });
        id
    }

    pub fn set_parent(&self, block: Uuid, parent: BlockParent) {
        self.push(GraphCommand::SetParent { id: block, parent });
    }

    /// Names the block, or clears its name; refuses a name past `MAX_NAME_BYTES` (a rename shows
    /// why), where one taken from content is cut to it first (`metadata::clip_name`). Answers the
    /// change's id, for `step_changes`.
    pub fn set_name(&self, block: Uuid, name: Option<String>) -> Result<Uuid, String> {
        let bytes = name.as_ref().map_or(0, String::len);
        if bytes > MAX_NAME_BYTES {
            return Err(name_too_long());
        }
        let change = Uuid::now_v7();
        let named = be_block_content::NAME.definition(name.as_ref());
        self.define_as(block, Some(change), named);
        Ok(change)
    }

    pub fn define(&self, block: Uuid, definition: Definition) {
        self.define_as(block, None, definition);
    }

    fn define_as(&self, id: Uuid, change: Option<Uuid>, (key, value): Definition) {
        self.push(GraphCommand::Define {
            id,
            change,
            key,
            value,
        });
    }

    fn push(&self, command: GraphCommand) {
        let host = self.host();
        host.graph.push(command);
        host.waker.wake();
    }

    /// Opens a block for the person, as `request` says: in which editor, through which container,
    /// at which place, and whether it takes the keyboard from this editor.
    pub fn open(&self, request: OpenRequest) {
        self.host().opens.borrow_mut().push(request);
    }

    /// The undo history of a block, none until the host answers: its head changes with every
    /// edit saved.
    pub fn history(&self, block: Uuid) -> Live<Option<BlockHistory>> {
        let subject = BlockSubject::History(block);
        self.answered(subject, |value| match value {
            BlockValue::History(history) => Some(*history),
            _ => None,
        })
    }

    /// The state of an artifact block, none until the host answers, or where it knows of none.
    pub fn artifact(&self, block: Uuid) -> Live<Option<ArtifactState>> {
        let subject = BlockSubject::Artifact(block);
        self.answered(subject, |value| match value {
            BlockValue::Artifact(state) => state.clone(),
            _ => None,
        })
    }

    /// The head stored for a block.
    pub fn stored_head(&self, block: Uuid) -> Live<Ready<HeadRead>> {
        let subject = BlockSubject::Head(block);
        self.awaited(subject, |value| match value {
            BlockValue::Head(head) => Ok(head.clone()),
            _ => Err(Pending::Loading),
        })
        .held_by(self.host().graph.watches.hold(subject))
    }

    /// Where the editor's own block stands against its repository.
    pub fn version_status(&self) -> Live<Ready<be_sdk_api::VersionStatus>> {
        self.host().graph.watches.keep(BlockSubject::Version);
        self.awaited(BlockSubject::Version, |value| match value {
            BlockValue::Version(status) => Ok(status.clone()),
            _ => Err(Pending::Loading),
        })
    }

    /// The accounts that may view the editor's own block, each named by its contact card or by
    /// what the server says (`BlockMember::verified`), answered again as they change.
    pub fn members(&self) -> Live<Ready<Vec<BlockMember>>> {
        self.host().graph.watches.keep(BlockSubject::Members);
        self.awaited(BlockSubject::Members, |value| match value {
            BlockValue::Members(Ok(members)) => Ok(members.clone()),
            BlockValue::Members(Err(failure)) => Err(Pending::Failed(failure.to_string())),
            _ => Err(Pending::Loading),
        })
    }

    /// A search's latest results (projects/be3/guides/blocks/host.md, "Search"): none until the
    /// host answers, which it does again whenever an index changes.
    pub fn search(&self, search: crate::Search) -> Live<Option<crate::SearchResults>> {
        let held = self.host().watched_searches.hold(search.clone());
        let (editor, asked) = (*self, search.clone());
        Live::new(self.host().told(), Subject::Search(search), move || {
            editor.host().searches.borrow().get(&asked).cloned()
        })
        .held_by(held)
    }

    /// The types blocks have, by which they are named and opened.
    pub fn block_types(&self) -> Live<Rc<BlockCatalog>> {
        let editor = *self;
        Live::new(self.host().told(), Subject::Catalog, move || {
            Rc::clone(&editor.host().block_types.borrow())
        })
    }

    pub fn undo(&self, block: Uuid) {
        self.host().command(block, BlockCommand::Undo);
    }

    pub fn redo(&self, block: Uuid) {
        self.host().command(block, BlockCommand::Redo);
    }

    /// Takes back (`undone`), or makes again, the changes this editor, or another with its view
    /// block, asked for by those ids, in the order they were asked for: all of them or none,
    /// answered once they are.
    pub fn step_changes(&self, changes: &[Uuid], undone: bool) -> Asked<Stepped> {
        Asked::of(
            self.host()
                .ask(|| host_services::step_changes(changes.to_vec(), undone)),
        )
    }

    /// Whether any of the changes asked for by those ids was made, once none is under way: the
    /// person was told why one was refused.
    pub fn changes_made(&self, changes: &[Uuid]) -> Asked<bool> {
        Asked::of(
            self.host()
                .ask(|| host_services::changes_made(changes.to_vec())),
        )
    }

    /// Acts on the repository the editor's block is in.
    pub fn version(&self, command: be_sdk_api::VersionCommand) {
        let host = self.host();
        host.command(self.block_id(), BlockCommand::Version(command));
    }

    /// Asks the host to show the block's version history, at `commit` when named.
    pub fn show_history(&self, block: Uuid, commit: Option<[u8; 32]>) {
        self.host().command(block, BlockCommand::History(commit));
    }

    /// Answers the change's id, for `step_changes`.
    pub fn restore_block(&self, block: Uuid) -> Uuid {
        let change = Uuid::now_v7();
        let restore = BlockCommand::Restore { change };
        self.host().command(block, restore);
        change
    }

    /// Answers the change's id, for `step_changes`.
    pub fn delete_block(&self, block: Uuid, block_type: Uuid, source: BlockParent) -> Uuid {
        let change = Uuid::now_v7();
        self.host().command(
            block,
            BlockCommand::Delete {
                change,
                block_type,
                source,
            },
        );
        change
    }

    /// Answers the change's id, for `step_changes`.
    pub fn move_block(
        &self,
        block: Uuid,
        block_type: Uuid,
        source: BlockParent,
        destination: Uuid,
        is_reference: bool,
    ) -> Uuid {
        let change = Uuid::now_v7();
        self.host().command(
            block,
            BlockCommand::Move {
                change,
                block_type,
                source,
                destination,
                is_reference,
            },
        );
        change
    }

    /// Puts `block` after `after` among the children of `parent`, or first, where it follows
    /// `from` now. Answers the change's id, for `step_changes`.
    pub fn reorder_block(
        &self,
        block: Uuid,
        parent: Uuid,
        from: Option<Uuid>,
        after: Option<Uuid>,
    ) -> Uuid {
        let change = Uuid::now_v7();
        self.host().command(
            block,
            BlockCommand::Reorder {
                change,
                parent,
                from,
                after,
            },
        );
        change
    }

    /// Puts `block` in `parent`, a block or the root, or a link to it (`linked`): one made
    /// there already stays, and taking that back deletes it. Answers the change's id, for
    /// `step_changes`.
    pub fn place_block(
        &self,
        block: Uuid,
        block_type: Uuid,
        parent: BlockParent,
        linked: bool,
    ) -> Uuid {
        let change = Uuid::now_v7();
        self.host().command(
            block,
            BlockCommand::Place {
                change,
                block_type,
                parent,
                linked,
            },
        );
        change
    }

    pub fn unlink_block(&self, block: Uuid, container: Uuid) {
        self.host()
            .command(block, BlockCommand::Unlink { container });
    }

    pub fn leave_block(&self, block: Uuid) {
        self.host().command(block, BlockCommand::Leave);
    }

    pub fn replace_content<C: be_block_content::BlockContent>(&self, block: Uuid, content: &C) {
        self.host()
            .replace_written(block, C::CONTENT_TYPE, content.written());
    }

    /// The block's revisions, whole or what changed after `since` (`revisions-page`).
    pub fn revisions(
        &self,
        block: Uuid,
        since: Option<u64>,
    ) -> Asked<Result<RevisionsPage, Failure>> {
        Asked::of(
            self.host()
                .ask(|| host_services::list_revisions(block, since)),
        )
    }

    /// A temporary block showing `commit`, for a separate read-only editor. The host isolates
    /// it from live updates and rejects edits from it and its nested editors (which show their
    /// blocks' current content). It stays open while the `RevisionPreview` is held.
    pub fn preview_revision(
        &self,
        block: Uuid,
        commit: [u8; 32],
    ) -> Asked<Result<RevisionPreview, Failure>> {
        let held = self
            .host()
            .ask(|| host_services::RevisionPreview::new(block, commit));
        let opened = held.opened();
        Asked::from_future(async move {
            match opened.await {
                Ok(Ok(block)) => Some(Ok(RevisionPreview { block, _held: held })),
                Ok(Err(failure)) => Some(Err(failure)),
                // Canceled means the editor or the app is going away (the host ended the wait
                // or the resource with it): no one is left to tell, so the ask answers nothing,
                // as `Asked` does for every canceled call.
                Err(OpError::Canceled) => None,
                Err(error) => Some(Err(Failure::from(error))),
            }
        })
    }

    pub fn restore_revision(&self, block: Uuid, commit: [u8; 32]) -> Asked<Result<(), Failure>> {
        Asked::of(
            self.host()
                .ask(|| host_services::restore_revision(block, commit)),
        )
    }

    pub fn share(&self, block: Uuid) {
        self.host().command(block, BlockCommand::Share);
    }

    /// Whether the account has a server to share through (`opening.offers-share`), which a local
    /// account has not: it is shown no access a block is viewed at and nothing shared with it, and
    /// Share offers to attach it to one that has (`Editor::attach_account`).
    /// Whether a block may be shared is its access, apart from this (projects/be3/guides/apps/host_services.md,
    /// "Offered and permitted").
    pub fn offers_share(&self) -> bool {
        self.host().offers_share.get()
    }

    /// How many people who may not view one of `blocks` may once they are moved into `place`. Fails
    /// where that can't be told, as offline.
    pub fn count_gaining(&self, blocks: Vec<Uuid>, place: Uuid) -> Asked<Result<u32, Failure>> {
        Asked::of(
            self.host()
                .ask(|| host_services::count_gaining(blocks, place)),
        )
    }

    pub fn list_access(&self, block: Uuid) -> Asked<Result<AccessListing, Failure>> {
        Asked::of(self.host().ask(|| host_services::list_access(block)))
    }

    /// Fails with the message to show where the person shared when the server could not take
    /// it (offline, it needs the server).
    pub fn set_access(
        &self,
        block: Uuid,
        account: Uuid,
        access: AccessLevel,
    ) -> Asked<Result<(), Failure>> {
        Asked::of(
            self.host()
                .ask(|| host_services::set_access(block, account, access)),
        )
    }

    /// Shows the Export dialog of `block`, running its editor's exporter `exporter` from
    /// `settings` (empty for the exporter's defaults; projects/be3/guides/apps/editor.md, "Exporting").
    pub fn export_block_with(&self, block: Uuid, exporter: &str, settings: Vec<u8>) {
        self.host().command(
            block,
            BlockCommand::Export(be_sdk_api::ExportRequest {
                exporter: exporter.to_owned(),
                settings,
            }),
        );
    }

    fn answered<T: 'static>(
        &self,
        subject: BlockSubject,
        read: fn(&BlockValue) -> Option<T>,
    ) -> Live<Option<T>> {
        let editor = *self;
        Live::new(self.host().told(), Subject::Block(subject), move || {
            let host = editor.host();
            host.answered.borrow().get(&subject).and_then(read)
        })
        .held_by(self.host().graph.watches.hold(subject))
    }

    fn awaited<T: 'static>(
        &self,
        subject: BlockSubject,
        read: fn(&BlockValue) -> Ready<T>,
    ) -> Live<Ready<T>> {
        let editor = *self;
        Live::awaited(self.host().told(), Subject::Block(subject), move || {
            let host = editor.host();
            host.answered
                .borrow()
                .get(&subject)
                .map_or(Err(Pending::Loading), read)
        })
    }
}
