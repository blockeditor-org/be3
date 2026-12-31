use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use be_block_content::{BlockMetadata, Entries};
use be_lib_ready::{Pending, Ready};
use be_sdk_api::blocks::BlockSubject;
use be_sdk_api::{AccessLevel, BlockParent, BlockQuery, BlockSize};
use uuid::Uuid;

use crate::live::{Live, Subject, Told};
use crate::state::{Counted, Subscription};

const RETIRED: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct BlockInfo {
    pub id: Uuid,
    pub block_type: Uuid,
    pub author: Option<Uuid>,
    pub parent: Option<BlockParent>,
    pub references: Vec<Uuid>,
    pub access: AccessLevel,
    /// Edits of the block are refused for now though `access` would allow them, as ones made here
    /// were discarded. It may still be shared.
    pub edits_refused: bool,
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

impl BlockInfo {
    pub fn new(id: Uuid, block_type: Uuid, parent: BlockParent) -> Self {
        Self {
            id,
            block_type,
            author: Some(Uuid::nil()),
            parent: Some(parent),
            references: Vec::new(),
            access: AccessLevel::Manage,
            edits_refused: false,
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

    /// Whether an edit of the block is taken now.
    pub fn can_edit(&self) -> bool {
        self.access.can_edit() && !self.edits_refused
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
            block_id: self.id,
            block_type: self.block_type,
            author: self.author,
            parent: self.parent,
            references: self.references.clone(),
            access: self.access,
            edits_refused: self.edits_refused,
            metadata: be_sdk_api::BlockMetadata {
                defined: self.metadata.defined.clone(),
                derived: self.metadata.derived.clone(),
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
            id: info.block_id,
            block_type: info.block_type,
            author: info.author,
            parent: info.parent,
            references: info.references,
            access: info.access,
            edits_refused: info.edits_refused,
            metadata: BlockMetadata {
                defined: info.metadata.defined,
                derived: info.metadata.derived,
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
        /// The id `Editor::step_changes` takes it back by, if it may.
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
    /// What the editor watches through `blocks.watch`, but for what it watches as a whole
    /// (`Host::take_block_subjects`).
    pub(crate) watches: Counted<BlockSubject>,
    results: RefCell<HashMap<BlockQuery, Ready<Vec<BlockInfo>>>>,
    retired: RefCell<VecDeque<(BlockQuery, Vec<BlockInfo>)>>,
    known: RefCell<HashMap<Uuid, BlockInfo>>,
    commands: RefCell<Vec<GraphCommand>>,
    /// The sizes the host said of the blocks each query lists, while `Editor::block_size`
    /// follows one.
    sizes: RefCell<HashMap<BlockQuery, HashMap<Uuid, BlockSize>>>,
    pub(crate) told: Rc<Told>,
}

impl GraphState {
    pub(crate) fn watch(&self, query: BlockQuery) -> Subscription {
        let subject = BlockSubject::Blocks(query);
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
            let held = self.watches.holds(&BlockSubject::Blocks(*query));
            if !held && let Ok(blocks) = blocks {
                retired.push_back((*query, std::mem::take(blocks)));
            }
            held
        });
        while retired.len() > RETIRED {
            retired.pop_front();
        }
        let watched = |query: &BlockQuery| self.watches.holds(&BlockSubject::Sizes(*query));
        self.sizes.borrow_mut().retain(|query, _| watched(query));
    }

    pub(crate) fn set_sizes(&self, query: BlockQuery, sizes: Vec<BlockSize>) {
        let sizes: HashMap<_, _> = sizes
            .into_iter()
            .map(|size| (size.block_id, size))
            .collect();
        self.watches.heard(&BlockSubject::Sizes(query));
        let before = self.sizes.borrow_mut().insert(query, sizes);
        let sizes = self.sizes.borrow();
        for subject in self.told.heard() {
            if let Subject::Size(of, id) = subject
                && of == query
                && before.as_ref().map(|before| before.get(&id)) != Some(sizes[&query].get(&id))
            {
                self.told.note(subject);
            }
        }
        drop(sizes);
        self.told.tell();
    }

    fn know(&self, block: BlockInfo) {
        let id = block.id;
        let previous = self.known.borrow_mut().insert(id, block);
        if previous.as_ref() != self.known.borrow().get(&id) {
            self.told.note(Subject::Info(id));
        }
    }

    pub(crate) fn set_result(&self, query: BlockQuery, blocks: Vec<BlockInfo>) {
        for block in &blocks {
            self.know(block.clone());
        }
        if let BlockQuery::Block(id) = query
            && blocks.is_empty()
            && self.known.borrow_mut().remove(&id).is_some()
        {
            self.told.note(Subject::Info(id));
        }
        self.answer(query, Ok(blocks));
    }

    pub(crate) fn set_failure(&self, query: BlockQuery, error: String) {
        self.answer(query, Err(Pending::Failed(error)));
    }

    pub(crate) fn set_waiting(&self, query: BlockQuery) {
        self.answer(query, Err(Pending::Loading));
    }

    fn answer(&self, query: BlockQuery, answer: Ready<Vec<BlockInfo>>) {
        self.watches.heard(&BlockSubject::Blocks(query));
        let failed = self.failing();
        let before = self.results.borrow_mut().insert(query, answer);
        let before = before.unwrap_or(Err(Pending::Loading));
        let results = self.results.borrow();
        if before != results[&query] {
            self.told.note(Subject::Block(BlockSubject::Blocks(query)));
        }
        if order(&before) != order(&results[&query]) {
            self.told.note(Subject::Order(query));
        }
        drop(results);
        if self.failing() != failed {
            self.told.note(Subject::Failing);
        }
        self.told.tell();
    }

    pub(crate) fn failing(&self) -> bool {
        let results = self.results.borrow();
        let mut results = results.values();
        results.any(|result| matches!(result, Err(Pending::Failed(_))))
    }

    pub(crate) fn result<T>(
        &self,
        query: BlockQuery,
        read: impl FnOnce(&Vec<BlockInfo>) -> T,
    ) -> Ready<T> {
        match self.results.borrow().get(&query) {
            Some(Ok(blocks)) => Ok(read(blocks)),
            Some(Err(why)) => Err(why.clone()),
            None => Err(Pending::Loading),
        }
    }

    pub(crate) fn known(&self, id: Uuid) -> Option<BlockInfo> {
        self.known.borrow().get(&id).cloned()
    }

    /// Whether `id` may be edited, once it is listed.
    pub(crate) fn can_edit(&self, id: Uuid) -> Option<bool> {
        let known = self.known.borrow();
        known.get(&id).map(BlockInfo::can_edit)
    }

    pub(crate) fn access(&self, id: Uuid) -> AccessLevel {
        let known = self.known.borrow();
        known.get(&id).map_or(AccessLevel::None, |info| info.access)
    }

    pub(crate) fn size(&self, query: BlockQuery, id: Uuid) -> Ready<Option<BlockSize>> {
        let sizes = self.sizes.borrow();
        let sizes = sizes.get(&query).ok_or(Pending::Loading)?;
        Ok(sizes.get(&id).copied())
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
            self.told.tell();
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
            self.told.tell();
        }
    }

    pub(crate) fn take_commands(&self) -> Vec<GraphCommand> {
        std::mem::take(&mut self.commands.borrow_mut())
    }
}

fn order(blocks: &Ready<Vec<BlockInfo>>) -> Result<Vec<Uuid>, &Pending> {
    let blocks = blocks.as_ref()?;
    Ok(blocks.iter().map(|block| block.id).collect())
}

/// The blocks a query lists (`Editor::blocks`).
pub type BlockList = Live<Ready<Vec<BlockInfo>>>;

/// A full-text search over names and content (projects/be3/guides/blocks/host.md, "Search"): words, `"quoted
/// phrases"`, the last word a prefix, over everything the account views or within a block's tree.
/// Without text it lists the blocks there are: of `types` the newest first, of any those opened last
/// before the others. `Editor::search` answers it again whenever a name or an index it read changes.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Search {
    pub text: String,
    pub within: Option<Uuid>,
    /// The types whose blocks are found by name; of any, for none.
    pub types: Vec<Uuid>,
    /// The most blocks found by name.
    pub most: u32,
}

#[cfg(test)]
mod tests;
