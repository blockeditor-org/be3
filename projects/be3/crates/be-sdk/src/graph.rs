use be_lib_stable_hash::HashMap;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, VecDeque};
use std::rc::Rc;

use be_block_content::{BlockMetadata, Definition, Entries};
use be_sdk_api::{AccessLevel, BlockLocation};
use uuid::Uuid;

use crate::host::Waker;
use crate::link::Subject;
use crate::state::{Callbacks, Counted, Subscription, Unready};

const RETIRED: usize = 64;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BlockParent {
    Detached,
    Root,
    Block(Uuid),
    /// The account's Unfiled, for a block made without a place the person chose. The host
    /// resolves it to the account's own, and a block in it reads back as `Unfiled`, so an
    /// editor never learns its id.
    Unfiled,
}

impl BlockParent {
    pub const fn block(self) -> Option<Uuid> {
        match self {
            Self::Block(id) => Some(id),
            Self::Detached | Self::Root | Self::Unfiled => None,
        }
    }

    pub fn encode(self) -> BlockLocation {
        match self {
            Self::Root => BlockLocation::Root,
            Self::Detached => BlockLocation::Detached,
            Self::Block(id) => BlockLocation::Block(id.into_bytes()),
            Self::Unfiled => BlockLocation::Unfiled,
        }
    }

    pub fn decode(location: BlockLocation) -> Self {
        match location {
            BlockLocation::Root => Self::Root,
            BlockLocation::Detached => Self::Detached,
            BlockLocation::Block(id) => Self::Block(Uuid::from_bytes(id)),
            BlockLocation::Unfiled => Self::Unfiled,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum BlockQuery {
    Roots,
    Detached,
    Shared,
    /// What is in the account's Unfiled, whose id an editor never learns.
    Unfiled,
    Children(Uuid),
    References(Uuid),
    Backrefs(Uuid),
    Parents(Uuid),
    Block(Uuid),
    OpenSettings(Uuid),
    /// The blocks offered to this account to own, not yet accepted or withdrawn.
    OwnerOffers,
}

impl BlockQuery {
    pub fn encode(self) -> be_sdk_api::BlockQuery {
        use be_sdk_api::BlockQuery as Wire;
        match self {
            Self::Roots => Wire::Roots,
            Self::Detached => Wire::Detached,
            Self::Shared => Wire::Shared,
            Self::Unfiled => Wire::Unfiled,
            Self::Children(id) => Wire::Children(id.into_bytes()),
            Self::References(id) => Wire::References(id.into_bytes()),
            Self::Backrefs(id) => Wire::Backrefs(id.into_bytes()),
            Self::Parents(id) => Wire::Parents(id.into_bytes()),
            Self::Block(id) => Wire::Block(id.into_bytes()),
            Self::OpenSettings(id) => Wire::OpenSettings(id.into_bytes()),
            Self::OwnerOffers => Wire::OwnerOffers,
        }
    }

    pub fn decode(query: be_sdk_api::BlockQuery) -> Self {
        use be_sdk_api::BlockQuery as Wire;
        match query {
            Wire::Roots => Self::Roots,
            Wire::Detached => Self::Detached,
            Wire::Shared => Self::Shared,
            Wire::Unfiled => Self::Unfiled,
            Wire::Children(id) => Self::Children(Uuid::from_bytes(id)),
            Wire::References(id) => Self::References(Uuid::from_bytes(id)),
            Wire::Backrefs(id) => Self::Backrefs(Uuid::from_bytes(id)),
            Wire::Parents(id) => Self::Parents(Uuid::from_bytes(id)),
            Wire::Block(id) => Self::Block(Uuid::from_bytes(id)),
            Wire::OpenSettings(id) => Self::OpenSettings(Uuid::from_bytes(id)),
            Wire::OwnerOffers => Self::OwnerOffers,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockInfo {
    pub id: Uuid,
    pub block_type: Uuid,
    pub author: Option<Uuid>,
    pub parent: Option<BlockParent>,
    pub references: Vec<Uuid>,
    pub access: AccessLevel,
    pub metadata: BlockMetadata,
    pub locked: bool,
    pub deleted: bool,
    pub sets_access: bool,
    /// The host is offline and holds no version of the block's content whole, so the block can
    /// be neither opened nor changed until it reconnects.
    pub out_of_reach: bool,
    /// What of the block's content does not read, unless that may pass.
    pub unreadable: Option<be_sdk_api::Unreadable>,
    /// How many things in the block's content this account has not read, for a type that
    /// counts them (a chat's new messages): what a row shows as a badge. Zero otherwise.
    pub unread: u32,
}

/// What a block takes on the server: known only while a `SizesWatch` follows it, as it changes
/// with every edit in the block or below it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BlockSize {
    /// Bytes the server keeps for this block alone, history included.
    pub own: u64,
    /// `own` plus each child's `tree`, as the server counts them.
    pub tree: u64,
}

impl From<be_sdk_api::BlockSize> for BlockSize {
    fn from(size: be_sdk_api::BlockSize) -> Self {
        Self {
            own: size.own,
            tree: size.tree,
        }
    }
}

impl BlockInfo {
    pub fn new(id: Uuid, block_type: Uuid, parent: BlockParent) -> Self {
        Self {
            id,
            block_type,
            author: Some(Uuid::nil()),
            parent: Some(parent),
            references: Vec::new(),
            access: AccessLevel::Manage,
            metadata: BlockMetadata::default(),
            locked: false,
            deleted: false,
            sets_access: false,
            out_of_reach: false,
            unreadable: None,
            unread: 0,
        }
    }

    pub fn name(&self) -> Option<String> {
        self.metadata.name()
    }

    pub fn file_name(&self) -> Option<String> {
        self.metadata
            .get(&be_block_content::INTRINSIC_NAME)
            .filter(|name| !name.is_empty())
            .or_else(|| self.name())
    }

    pub fn no_access(&self) -> bool {
        !self.access.can_view()
    }

    /// Whether the block opens. One this account may only join opens as a Join member, with
    /// no content (projects/be3/guides/blocks/hosted.md, "Access"), so it is reached, named by its type.
    pub fn reach(&self) -> be_sdk_ui::Reach {
        match (self.access.can_join(), self.locked) {
            (false, _) => be_sdk_ui::Reach::NoAccess,
            (true, true) => be_sdk_ui::Reach::Locked,
            (true, false) => be_sdk_ui::Reach::Open,
        }
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.metadata.insert(&be_block_content::NAME, &name.into());
    }

    pub fn set_intrinsic_name(&mut self, name: impl Into<String>) {
        self.metadata
            .insert(&be_block_content::INTRINSIC_NAME, &name.into());
    }

    pub fn set_thumbhash(&mut self, thumbhash: &be_block_content::Thumbhash) {
        self.metadata
            .insert(&be_block_content::THUMBHASH, thumbhash);
    }

    pub fn named_by_hand(&self) -> bool {
        self.metadata.named_by_hand()
    }

    pub fn artifact(&self) -> Option<be_block_content::Artifact> {
        self.metadata.get(&be_block_content::ARTIFACT)
    }

    pub fn thumbhash(&self) -> Option<be_block_content::Thumbhash> {
        self.metadata.get(&be_block_content::THUMBHASH)
    }

    pub fn is_artifact(&self) -> bool {
        self.metadata.contains(&be_block_content::ARTIFACT)
    }

    pub fn label(&self, types: &dyn be_sdk_ui::BlockTypes) -> be_sdk_ui::BlockLabel {
        be_sdk_ui::BlockLabel::new(
            types,
            self.block_type,
            self.name().as_deref(),
            self.named_by_hand(),
        )
        .reached(self.reach())
        .deleted(self.deleted)
    }

    pub fn encode(&self) -> be_sdk_api::BlockInfo {
        be_sdk_api::BlockInfo {
            block_id: self.id.into_bytes(),
            block_type: self.block_type.into_bytes(),
            author: self.author.map(Uuid::into_bytes),
            parent: self.parent.map(BlockParent::encode),
            references: self.references.iter().map(|id| id.into_bytes()).collect(),
            access: self.access,
            metadata: be_sdk_api::BlockMetadata {
                defined: wire_entries(&self.metadata.defined),
                derived: wire_entries(&self.metadata.derived),
            },
            locked: self.locked,
            deleted: self.deleted,
            sets_access: self.sets_access,
            out_of_reach: self.out_of_reach,
            unreadable: self.unreadable,
            unread: self.unread,
        }
    }

    pub fn decode(info: be_sdk_api::BlockInfo) -> Self {
        Self {
            id: Uuid::from_bytes(info.block_id),
            block_type: Uuid::from_bytes(info.block_type),
            author: info.author.map(Uuid::from_bytes),
            parent: info.parent.map(BlockParent::decode),
            references: info.references.into_iter().map(Uuid::from_bytes).collect(),
            access: info.access,
            metadata: BlockMetadata {
                defined: entries_of(info.metadata.defined),
                derived: entries_of(info.metadata.derived),
            },
            locked: info.locked,
            deleted: info.deleted,
            sets_access: info.sets_access,
            out_of_reach: info.out_of_reach,
            unreadable: info.unreadable,
            unread: info.unread,
        }
    }
}

pub fn wire_entries(entries: &Entries) -> be_sdk_api::MetadataEntries {
    entries
        .iter()
        .map(|(key, value)| (key.into_bytes(), value.clone()))
        .collect()
}

pub fn entries_of(entries: be_sdk_api::MetadataEntries) -> Entries {
    entries
        .into_iter()
        .map(|(key, value)| (Uuid::from_bytes(key), value))
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum GraphCommand {
    Create {
        id: Uuid,
        block_type: Uuid,
        parent: BlockParent,
        defined: Entries,
        content: Option<be_lib_parts::WrittenContent>,
        /// Readable by this account alone (`KindVisibility::Owner`).
        owner_only: bool,
    },
    /// A block of the type that takes a file the host stored for the editor (`StoredFile`),
    /// which the host's types decide (`blocks.create-block-of-file`).
    CreateOfFile {
        id: Uuid,
        parent: BlockParent,
        name: String,
        /// The file's part, as the app protocol names it (be-sdk-api's `StoredFile.stored`).
        stored: Vec<u8>,
    },
    SetParent {
        id: Uuid,
        parent: BlockParent,
    },
    Define {
        id: Uuid,
        /// The id `EditorHost::step_changes` takes it back by, if it may.
        change: Option<Uuid>,
        key: Uuid,
        value: Option<Vec<u8>>,
    },
    /// Any other `blocks.act`, kept in order with the graph changes around it.
    Act {
        id: Uuid,
        command: be_sdk_api::BlockCommand,
    },
}

#[derive(Default)]
pub(crate) struct GraphState {
    /// What the editor watches through `block-watch`, but for what it watches as a whole
    /// (`EditorHost::take_block_subjects`).
    pub(crate) watches: Counted<Subject>,
    results: RefCell<HashMap<BlockQuery, Result<Vec<BlockInfo>, Unready>>>,
    retired: RefCell<VecDeque<(BlockQuery, Vec<BlockInfo>)>>,
    known: RefCell<HashMap<Uuid, BlockInfo>>,
    revision: Cell<u64>,
    changed_queries: RefCell<BTreeSet<BlockQuery>>,
    /// The queries whose blocks, or their order, changed since announced: a change to one block's
    /// info alone (its name) is in `changed_blocks`, not here.
    changed_orders: RefCell<BTreeSet<BlockQuery>>,
    changed_blocks: RefCell<BTreeSet<Uuid>>,
    pub(crate) changes: crate::state::ChangeFlags,
    ready: RefCell<Option<Rc<dyn Fn() -> bool>>>,
    commands: RefCell<Vec<GraphCommand>>,
    on_query: Callbacks<BlockQuery, dyn Fn()>,
    on_order: Callbacks<BlockQuery, dyn Fn()>,
    on_info: Callbacks<Uuid, dyn Fn()>,
    /// The sizes the host said of the blocks each query lists, while a `SizesWatch` follows it.
    sizes: RefCell<HashMap<BlockQuery, HashMap<Uuid, BlockSize>>>,
    changed_sizes: RefCell<BTreeSet<(BlockQuery, Uuid)>>,
    on_size: Callbacks<(BlockQuery, Uuid), dyn Fn()>,
    on_any: Callbacks<(), dyn Fn()>,
}

impl GraphState {
    pub(crate) fn defer_unless(&self, ready: Rc<dyn Fn() -> bool>) {
        *self.ready.borrow_mut() = Some(ready);
    }

    fn changed(&self) {
        let ready = self.ready.borrow().clone();
        match ready.is_none_or(|ready| ready()) {
            true => self.announce(),
            false => self.changes.raise(),
        }
    }

    fn announce(&self) {
        let queries = std::mem::take(&mut *self.changed_queries.borrow_mut());
        let orders = std::mem::take(&mut *self.changed_orders.borrow_mut());
        let blocks = std::mem::take(&mut *self.changed_blocks.borrow_mut());
        let sizes = std::mem::take(&mut *self.changed_sizes.borrow_mut());
        if queries.is_empty() && blocks.is_empty() && sizes.is_empty() {
            return;
        }
        if !(queries.is_empty() && blocks.is_empty()) {
            self.revision.set(self.revision.get() + 1);
        }
        let runs = self
            .on_query
            .of(&queries)
            .into_iter()
            .chain(self.on_order.of(&orders))
            .chain(self.on_info.of(&blocks))
            .chain(self.on_size.of(&sizes));
        for run in runs.collect::<Vec<_>>() {
            run();
        }
        if !queries.is_empty() {
            for run in self.on_any.all() {
                run();
            }
        }
    }

    pub(crate) fn flush(&self) {
        self.announce();
    }

    fn watch(&self, query: BlockQuery) -> Subscription {
        let subject = Subject::Blocks(query);
        if !self.watches.holds(&subject) {
            let mut retired = self.retired.borrow_mut();
            if let Some(at) = retired.iter().position(|(held, _)| *held == query)
                && let Some((_, blocks)) = retired.remove(at)
            {
                self.results.borrow_mut().insert(query, Ok(blocks));
            }
        }
        self.watches.hold(subject)
    }

    /// Forgets what was heard of the queries nothing watches any more, but for the blocks of the
    /// latest `RETIRED`.
    pub(crate) fn let_go(&self) {
        let mut retired = self.retired.borrow_mut();
        self.results.borrow_mut().retain(|query, blocks| {
            let held = self.watches.holds(&Subject::Blocks(*query));
            if !held && let Ok(blocks) = blocks {
                retired.push_back((*query, std::mem::take(blocks)));
            }
            held
        });
        while retired.len() > RETIRED {
            retired.pop_front();
        }
        let watched = |query: &BlockQuery| self.watches.holds(&Subject::Sizes(*query));
        self.sizes.borrow_mut().retain(|query, _| watched(query));
    }

    pub(crate) fn set_sizes(&self, query: BlockQuery, sizes: HashMap<Uuid, BlockSize>) {
        self.watches.heard(&Subject::Sizes(query));
        let was = self.sizes.borrow_mut().insert(query, sizes);
        let (said, mut changed) = (self.sizes.borrow(), self.changed_sizes.borrow_mut());
        match was {
            // Everyone who asked is answered, for a block the query does not list too.
            None => changed.extend(
                self.on_size
                    .keys()
                    .into_iter()
                    .filter(|(of, _)| *of == query),
            ),
            Some(was) => {
                let ids: BTreeSet<Uuid> = was.keys().chain(said[&query].keys()).copied().collect();
                let differs = |id: &Uuid| was.get(id) != said[&query].get(id);
                changed.extend(ids.into_iter().filter(differs).map(|id| (query, id)));
            }
        }
        drop((said, changed));
        self.changed();
    }

    fn know(&self, block: BlockInfo) {
        let id = block.id;
        let previous = self.known.borrow_mut().insert(id, block);
        if previous.as_ref() != self.known.borrow().get(&id) {
            self.changed_blocks.borrow_mut().insert(id);
        }
    }

    pub(crate) fn set_result(&self, query: BlockQuery, blocks: Vec<BlockInfo>) {
        self.watches.heard(&Subject::Blocks(query));
        let reordered = match self.results.borrow().get(&query) {
            Some(Ok(was)) => {
                was.len() != blocks.len()
                    || was
                        .iter()
                        .zip(&blocks)
                        .any(|(was, block)| was.id != block.id)
            }
            _ => true,
        };
        if reordered {
            self.changed_orders.borrow_mut().insert(query);
        }
        for block in &blocks {
            self.know(block.clone());
        }
        if let BlockQuery::Block(id) = query
            && blocks.is_empty()
            && self.known.borrow_mut().remove(&id).is_some()
        {
            self.changed_blocks.borrow_mut().insert(id);
        }
        self.results.borrow_mut().insert(query, Ok(blocks));
        self.changed_queries.borrow_mut().insert(query);
        self.changed();
    }

    pub(crate) fn set_failure(&self, query: BlockQuery, error: String) {
        self.set_unready(query, Unready::Failed(error));
    }

    pub(crate) fn set_waiting(&self, query: BlockQuery) {
        self.set_unready(query, Unready::Loading);
    }

    fn set_unready(&self, query: BlockQuery, why: Unready) {
        self.watches.heard(&Subject::Blocks(query));
        self.results.borrow_mut().insert(query, Err(why));
        self.changed_queries.borrow_mut().insert(query);
        self.changed_orders.borrow_mut().insert(query);
        self.changed();
    }

    pub(crate) fn result(&self, query: BlockQuery) -> Result<Vec<BlockInfo>, Unready> {
        self.results
            .borrow()
            .get(&query)
            .cloned()
            .unwrap_or(Err(Unready::Loading))
    }

    pub(crate) fn known(&self, id: Uuid) -> Option<BlockInfo> {
        self.known.borrow().get(&id).cloned()
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision.get()
    }

    /// Asks `command` of the host. What it makes or names is known so at once, so an editor
    /// never shows the old name between a rename and the host's answer.
    pub(crate) fn push(&self, command: GraphCommand) {
        let known = match &command {
            GraphCommand::Create {
                id,
                block_type,
                parent,
                defined,
                ..
            } => {
                let mut info = BlockInfo::new(*id, *block_type, *parent);
                info.metadata.defined.clone_from(defined);
                Some(info)
            }
            GraphCommand::Define { id, key, value, .. } => self.known(*id).map(|mut info| {
                let defined = &mut info.metadata.defined;
                match value {
                    Some(value) => defined.insert(*key, value.clone()),
                    None => defined.remove(key),
                };
                info
            }),
            _ => None,
        };
        if let Some(info) = known {
            self.know(info);
            self.changed();
        }
        self.commands.borrow_mut().push(command);
    }

    /// The host refused a `Define` of block `id`, so what it last said of the block stands.
    pub(crate) fn refused(&self, id: Uuid) {
        let last = {
            let (results, retired) = (self.results.borrow(), self.retired.borrow());
            let answered = results.values().filter_map(|result| result.as_ref().ok());
            answered
                .chain(retired.iter().rev().map(|(_, blocks)| blocks))
                .flatten()
                .find(|block| block.id == id)
                .cloned()
        };
        if let Some(info) = last {
            self.know(info);
            self.changed();
        }
    }

    pub(crate) fn take_commands(&self) -> Vec<GraphCommand> {
        std::mem::take(&mut self.commands.borrow_mut())
    }
}

#[derive(Clone)]
pub struct BlockGraph {
    pub(crate) graph: Rc<GraphState>,
    pub(crate) waker: Waker,
    pub(crate) account: Rc<Cell<Uuid>>,
}

impl BlockGraph {
    pub fn account_id(&self) -> Uuid {
        self.account.get()
    }

    pub fn create<C: be_block_content::BlockContent>(
        &self,
        content: &C,
        parent: BlockParent,
    ) -> Uuid {
        self.create_with(
            C::CONTENT_TYPE,
            Some(content.written()),
            parent,
            BlockMetadata::default(),
        )
    }

    pub fn create_named<C: be_block_content::BlockContent>(
        &self,
        content: &C,
        parent: BlockParent,
        name: impl Into<String>,
    ) -> Uuid {
        self.create_with(
            C::CONTENT_TYPE,
            Some(content.written()),
            parent,
            BlockMetadata::named(name),
        )
    }

    pub fn create_with(
        &self,
        block_type: Uuid,
        content: Option<be_lib_parts::WrittenContent>,
        parent: BlockParent,
        metadata: BlockMetadata,
    ) -> Uuid {
        self.create_at(Uuid::now_v7(), block_type, content, parent, metadata, false)
    }

    /// Creates a block with the id given. With `owner_only`, only this account reads it, on any
    /// of its devices: a settings kind whose type says `KindVisibility::Owner`, made in the
    /// account's own settings.
    pub fn create_at(
        &self,
        id: Uuid,
        block_type: Uuid,
        content: Option<be_lib_parts::WrittenContent>,
        parent: BlockParent,
        metadata: BlockMetadata,
        owner_only: bool,
    ) -> Uuid {
        self.graph.push(GraphCommand::Create {
            id,
            block_type,
            parent,
            defined: metadata.defined,
            content,
            owner_only,
        });
        self.waker.wake();
        id
    }

    /// Makes a block under `parent` of the type that takes `file`, a file the host stored for
    /// the editor (one dropped on it), named after it and reusing its part: the host's types
    /// say which type takes it, by its name and first bytes, so the block is known by its type
    /// only once the host lists it.
    pub fn create_of_file(&self, file: &crate::StoredFile, parent: BlockParent) -> Uuid {
        let id = Uuid::now_v7();
        self.graph.push(GraphCommand::CreateOfFile {
            id,
            parent,
            name: file.name.clone(),
            stored: be_sdk_api::ops::encode(&file.stored),
        });
        self.waker.wake();
        id
    }

    pub fn set_parent(&self, id: Uuid, parent: BlockParent) {
        self.graph.push(GraphCommand::SetParent { id, parent });
        self.waker.wake();
    }

    /// Answers the change's id, for `EditorHost::step_changes`.
    pub fn set_name(&self, id: Uuid, name: Option<String>) -> Uuid {
        let change = Uuid::now_v7();
        let named = be_block_content::NAME.definition(name.as_ref());
        self.define_as(id, Some(change), named);
        change
    }

    pub fn define(&self, id: Uuid, definition: Definition) {
        self.define_as(id, None, definition);
    }

    fn define_as(&self, id: Uuid, change: Option<Uuid>, (key, value): Definition) {
        self.graph.push(GraphCommand::Define {
            id,
            change,
            key,
            value,
        });
        self.waker.wake();
    }

    pub fn watch(&self, query: BlockQuery) -> BlockWatch {
        let held = self.graph.watch(query);
        self.waker.wake();
        BlockWatch {
            _held: held,
            graph: Rc::clone(&self.graph),
            query,
        }
    }

    pub fn info(&self, id: Uuid) -> Option<BlockInfo> {
        self.graph.known(id)
    }

    pub fn access(&self, id: Uuid) -> AccessLevel {
        self.info(id).map_or(AccessLevel::None, |info| info.access)
    }

    pub fn revision(&self) -> u64 {
        self.graph.revision()
    }

    pub fn on_info(&self, id: Uuid, run: impl Fn() + 'static) -> Subscription {
        self.graph.on_info.add(id, Rc::new(run))
    }

    /// Whether the host failed to list something the editor watches, which it asks for again as
    /// `EditorHost::try_again` says so.
    pub fn failing(&self) -> bool {
        let results = self.graph.results.borrow();
        let mut results = results.values();
        results.any(|result| matches!(result, Err(Unready::Failed(_))))
    }

    /// Runs `run` when what a query found changed, or failed, whichever it is.
    pub fn on_any_change(&self, run: impl Fn() + 'static) -> Subscription {
        self.graph.on_any.add((), Rc::new(run))
    }

    /// Follows the sizes of the blocks `query` lists, until dropped.
    pub fn watch_sizes(&self, query: BlockQuery) -> SizesWatch {
        let held = self.graph.watches.hold(Subject::Sizes(query));
        self.waker.wake();
        SizesWatch {
            _held: held,
            graph: Rc::clone(&self.graph),
            query,
        }
    }
}

/// A full-text search over names and content (projects/be3/guides/blocks/host.md, "Search"): words, `"quoted
/// phrases"`, the last word a prefix, over everything the account views or within a block's tree.
/// Watched with `EditorHost::watch_search`, it is answered again whenever an index it read changes.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Search {
    pub text: String,
    pub within: Option<Uuid>,
}

/// A document a search found.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SearchHit {
    pub block: Uuid,
    /// The document within the block; empty for a block that is one document.
    pub key: String,
    /// The stretch of its text around the first match, or its start when only the block's
    /// name matched.
    pub snippet: String,
    /// The matched words, as byte ranges of `snippet`.
    pub matches: Vec<std::ops::Range<usize>>,
}

/// A search's answer, the best hit first.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SearchResults {
    pub hits: Vec<SearchHit>,
    /// Every edit this device made is indexed.
    pub complete: bool,
}

impl SearchResults {
    pub fn encode(&self) -> be_sdk_api::SearchResults {
        be_sdk_api::SearchResults {
            hits: self
                .hits
                .iter()
                .map(|hit| be_sdk_api::SearchHit {
                    block_id: hit.block.into_bytes(),
                    key: hit.key.clone(),
                    snippet: hit.snippet.clone(),
                    matches: hit
                        .matches
                        .iter()
                        .map(|range| (range.start as u32, range.end as u32))
                        .collect(),
                })
                .collect(),
            complete: self.complete,
        }
    }

    /// Drops match ranges that are not inside their snippet on character boundaries.
    pub fn decode(results: be_sdk_api::SearchResults) -> Self {
        Self {
            hits: results
                .hits
                .into_iter()
                .map(|hit| {
                    let matches = hit
                        .matches
                        .into_iter()
                        .map(|(start, end)| start as usize..end as usize)
                        .filter(|range| {
                            range.start <= range.end
                                && hit.snippet.is_char_boundary(range.start)
                                && hit.snippet.is_char_boundary(range.end)
                        })
                        .collect();
                    SearchHit {
                        block: Uuid::from_bytes(hit.block_id),
                        key: hit.key,
                        snippet: hit.snippet,
                        matches,
                    }
                })
                .collect(),
            complete: results.complete,
        }
    }
}

pub struct BlockWatch {
    _held: Subscription,
    graph: Rc<GraphState>,
    query: BlockQuery,
}

impl BlockWatch {
    pub fn read(&self) -> Result<Vec<BlockInfo>, Unready> {
        self.graph.result(self.query)
    }

    pub fn on_change(&self, run: impl Fn() + 'static) -> Subscription {
        self.graph.on_query.add(self.query, Rc::new(run))
    }

    /// The ids of the blocks found, in order: what `read` finds, without their info.
    pub fn ids(&self) -> Result<Vec<Uuid>, Unready> {
        match self.graph.results.borrow().get(&self.query) {
            Some(Ok(blocks)) => Ok(blocks.iter().map(|block| block.id).collect()),
            Some(Err(unready)) => Err(unready.clone()),
            None => Err(Unready::Loading),
        }
    }

    /// Runs `run` when the blocks found, or their order, change, or the query fails: not when only
    /// a found block's info changes, which `BlockGraph::on_info` tells of that block alone.
    pub fn on_order_change(&self, run: impl Fn() + 'static) -> Subscription {
        self.graph.on_order.add(self.query, Rc::new(run))
    }

    pub fn query(&self) -> BlockQuery {
        self.query
    }
}

/// Follows the sizes of the blocks a query lists, until dropped (`BlockGraph::watch_sizes`).
pub struct SizesWatch {
    _held: Subscription,
    graph: Rc<GraphState>,
    query: BlockQuery,
}

impl SizesWatch {
    /// The size of block `id`: loading until the host answers, and none of a block the query does
    /// not list or one whose size the host cannot say.
    pub fn of(&self, id: Uuid) -> Result<Option<BlockSize>, Unready> {
        let sizes = self.graph.sizes.borrow();
        let said = sizes.get(&self.query).ok_or(Unready::Loading)?;
        Ok(said.get(&id).copied())
    }

    /// Runs `run` when what `of` says of block `id` changes.
    pub fn on_change(&self, id: Uuid, run: impl Fn() + 'static) -> Subscription {
        self.graph.on_size.add((self.query, id), Rc::new(run))
    }
}

#[cfg(test)]
mod tests;
