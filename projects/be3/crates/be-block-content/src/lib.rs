//! The content core every block type is written against: `BlockContent` and the traits a type
//! adds to it, the metadata it describes itself with, `Root` for a `be_block_model` document,
//! blobs, and the small helpers a type module uses. A type module depends on this crate and not
//! on be-block, which holds the host's built-in types (projects/be3/guides/type_modules.md).

use std::{collections::HashSet, error::Error, fmt};

use be_block_commit::MergeResult;
pub use be_lib_parts::{LoadedPart, Part, PartRef, Stored};
use be_wasm_schema::{Decode, Encode};
use uuid::Uuid;

pub mod blob;
pub mod block_url;
pub mod editor_view;
pub mod history;
pub mod layered;
pub mod log;
pub mod metadata;
pub mod model;
pub mod plain;
pub mod presence;
pub mod setting;
pub mod settling;

pub use be_block_model;
pub use be_block_model::{Edit, Item, Locked, Misread, ObjectId, Touched};
pub use blob::{Blob, BlobKind, BlobOp};
pub use editor_view::{
    EditorView, EditorViewContent, StateKey, VIEW_TYPE, ViewRef, ViewState, ViewStateKind,
};
pub use layered::{Follows, KindRule, KindVisibility, Layered, layered, settings_changed_by_newer};
pub use log::{
    Along, KeptEntry, LogAppended, LogFold, LogImport, LogItem, LogNotAppended, LogPage, LogSearch,
    RefusedEntry, Signer,
};
pub use metadata::{
    ARTIFACT, ARTIFACT_MADE, Artifact, BlockMetadata, CREATED_BY, DELETED_FROM, Definition,
    DeletedFrom, EXECUTABLE, Entries, ICON, ICON_COLOR, INTRINSIC_NAME, LOCAL_ID, MY_FILES,
    MetaKey, NAME, Origin, ROW_PREFIX, SEARCH_INDEX, SETTINGS, THUMBHASH, THUMBNAIL, Thumbhash,
    VIEW_EDITOR,
};
pub use model::Root;
pub use setting::{Layers, Setting, SettingsLayer};
pub use settling::{Landed, Settling};

#[derive(Debug, Eq, PartialEq)]
pub enum ContentError {
    Malformed(&'static str),
    /// Of a newer build, which reads it (`Misread::Newer`).
    Newer(&'static str),
    Truncated,
}

impl ContentError {
    /// That `what` does not read, as `misread` says.
    pub fn of(what: &'static str, misread: Misread) -> Self {
        match misread {
            Misread::Damaged => Self::Malformed(what),
            Misread::Newer => Self::Newer(what),
        }
    }

    pub fn misread(&self) -> Misread {
        match self {
            Self::Malformed(_) | Self::Truncated => Misread::Damaged,
            Self::Newer(_) => Misread::Newer,
        }
    }
}

impl fmt::Display for ContentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(what) => write!(formatter, "stored content is malformed: {what}"),
            Self::Newer(what) => write!(
                formatter,
                "stored content is of a newer version of the app: {what}"
            ),
            Self::Truncated => formatter.write_str("stored content ended early"),
        }
    }
}

impl Error for ContentError {}

/// What is shown in place of a value this build does not read, as `misread` says.
pub fn unread(misread: Misread) -> &'static str {
    match misread {
        Misread::Newer => "From a newer version",
        Misread::Damaged => "Damaged",
    }
}

/// What the person is told when a change to `what` is not made because this build does not read it
/// (`LiveEdit::refuses_child`), as `misread` says.
pub fn not_changed(what: &str, misread: Misread) -> String {
    match misread {
        Misread::Newer => changed_by_newer(what),
        Misread::Damaged => format!(
            "Some of {what} is damaged. Replace or remove what is damaged there, then try again."
        ),
    }
}

/// What the person is told when a change to `what` is not made because a newer build changed it
/// into what this one does not read (`LiveEdit::refuses`).
pub fn changed_by_newer(what: &str) -> String {
    format!("A newer version of be-host changed {what}. Update this device to make changes there.")
}

/// What the person is told in place of a block whose content does not open: `misread` says why
/// this build does not read it, or None that it was not had, `gone` for good or not. The host logs
/// the reason in full.
pub fn unopened(misread: Option<Misread>, gone: bool) -> &'static str {
    match misread {
        Some(Misread::Newer) => {
            "A newer version of be-host changed this. Update this device to open it."
        }
        Some(Misread::Damaged) => "This is damaged, so it can't be read.",
        None if gone => "Part of this was lost, so it can't be opened.",
        None => "Not all of this is available on this device, so it can't be opened.",
    }
}

/// What the person is told as what this device made of the block called `named` does not combine with
/// what the server has of it since, as one of the two does not read, as `misread` says, or without
/// that as part of the server's is gone for good: it waits here.
pub fn uncombined(named: &str, misread: Option<Misread>) -> String {
    match misread {
        Some(Misread::Newer) => format!(
            "A newer version of be-host changed {named} too. What you changed stays on this device: update it to send that."
        ),
        Some(Misread::Damaged) => format!(
            "{named} was changed elsewhere too, and one of the two versions is damaged, so they can't be combined. What you changed stays on this device."
        ),
        None => format!(
            "{named} was changed elsewhere too, and part of that version was lost, so the two can't be combined. What you changed stays on this device."
        ),
    }
}

/// What the person is told in place of a block that does not open as changes this device made to it
/// and did not send are damaged, which they may discard.
pub const CHANGES_DAMAGED: &str = "Changes made to this on this device are damaged, so it can't be opened. Discard them among the unsent edits.";

/// What the person is told in place of a block that is nowhere, or nowhere this account may know of.
pub const NOWHERE: &str =
    "This isn't there. It may have been deleted, or you no longer have access to it.";

/// What the person is told offline in place of a block this device holds nothing of to open.
pub const NOT_HERE_YET: &str = "This isn't on this device yet. It opens once you're back online.";

/// What the person is told above a block some of whose content does not read, as `misread` says.
pub fn partly_unread(misread: Misread) -> String {
    match misread {
        Misread::Newer => changed_by_newer("some of this"),
        Misread::Damaged => "Some of this is damaged, so it can't be read.".to_owned(),
    }
}

/// How much of its stored form a replica of a type loads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Loads {
    Whole,
    /// Only the root's first part (`Part::Node`'s first child), such as a file's header; the
    /// rest stays in the store. `from_stored` gets a `Stored` holding only that part's bytes,
    /// `parts` hands the rest back as `Part::Reused`, and editors read it a range at a time
    /// (projects/be3/guides/blocks/apps.md, "Reading a range").
    FirstPart,
}

pub trait BlockContent: Sized + Send + Sync + 'static {
    const CONTENT_TYPE: Uuid;

    const LOADS: Loads = Loads::Whole;

    const FROZEN: bool = false;

    /// Whether what it holds may be a secret, such as a key to a service: a frame that carries it
    /// then says so (`be_wasm_password::HoldsSecrets`), so no recording keeps it.
    const HOLDS_SECRETS: bool = false;

    fn schema() -> String {
        String::new()
    }

    fn encode(&self) -> Vec<u8>;

    fn decode(bytes: &[u8]) -> Result<Self, ContentError>;

    /// The stored form as parts to save: their leaves, in order, are `encode()`, and a part
    /// unchanged since `from_stored` can be handed back as `Part::Reused`, so a save seals and
    /// uploads only what changed. Every replica must choose the same parts for the same
    /// content, since parts are sealed deterministically (projects/be3/decisions/deterministic_seal_nonce.md).
    fn parts(&self) -> Part<'_> {
        Part::from(self.encode())
    }

    /// It in the written form an editor hands the host (`be_lib_parts::WrittenContent`): in
    /// its parts when one is reused by its ref alone (a blob of a dropped file, `Blob::stored`),
    /// else whole, as one part, which a replica loading only the first part reads all of.
    fn written(&self) -> be_lib_parts::WrittenContent {
        let parts = self.parts();
        let written = match parts.flatten() {
            Some(whole) => be_lib_parts::WrittenContent::whole(whole),
            None => be_lib_parts::WrittenContent::of(&parts)
                .unwrap_or_else(|| be_lib_parts::WrittenContent::whole(self.encode())),
        };
        be_lib_parts::WrittenContent {
            secrets: be_wasm_password::HoldsSecrets(Self::HOLDS_SECRETS),
            ..written
        }
    }

    /// A save of `parts` wrote them as `saved` says, in the tree's pre-order
    /// (`Part::saved_as`): content that hands back unchanged parts as `Reused` keeps them, as
    /// `from_stored` does, so its next save sends only what changed since.
    fn saved(&mut self, saved: &[be_lib_parts::SavedPart]) {
        let _ = saved;
    }

    /// Decodes stored content, keeping the refs of the parts it was saved in for `parts`.
    fn from_stored(stored: &Stored) -> Result<Self, ContentError> {
        Self::decode(&stored.bytes)
    }

    /// Why this build does not read all of it, if it keeps some value it could not read as it was
    /// and refuses changes there.
    fn misread(&self) -> Option<Misread> {
        None
    }

    /// The bytes of a part this content hands back as `Part::Reused` and holds anyway, such as
    /// one it rebuilt from an operation that named the part by its hash and found to match
    /// (projects/be3/guides/type_modules.md, "Parts named by hash"), so reading it needs no `read-part`.
    fn reused_bytes(&self, part: PartRef) -> Option<std::borrow::Cow<'_, [u8]>> {
        let _ = part;
        None
    }

    fn references(&self) -> Vec<Uuid> {
        Vec::new()
    }

    fn references_in(&self, organization: Uuid) -> Vec<Uuid> {
        let _ = organization;
        self.references()
    }

    fn name(&self) -> Option<String> {
        None
    }

    /// What the metadata tells of the content besides its name. The server refuses a commit whose
    /// metadata is large, and the edit that made it so is ordered by then: a value the content
    /// bounds no length of is cut (`metadata::clip_name`).
    fn describe(&self, metadata: &mut BlockMetadata) {
        let _ = metadata;
    }

    /// The searchable text of the content, one `SearchDocument` per key, which the search index
    /// holds (projects/be3/guides/blocks/host.md, "Search"); none for a type that is not content-searchable.
    /// Content that loads only its first part reads the others with `parts`. `keys` (none for every
    /// document) and `indexed` (the parts the index already holds text from) only spare work: a
    /// type need not answer documents outside `keys`, nor read a part in `indexed`, so a snippet
    /// reads one part of a large block and reindexing it reads only its changed parts. The host
    /// drops documents outside `keys` and the bodies of documents whose source is in `indexed`
    /// whatever the type answers. Boxed, as a future returned from a trait method in another crate
    /// must be (projects/be3/guides/type_modules.md, "The generator").
    fn search_text(
        &self,
        keys: Option<&HashSet<String>>,
        indexed: &HashSet<PartRef>,
        parts: PartReader,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Vec<SearchDocument>, String>>>> {
        let _ = (keys, indexed, parts);
        Box::pin(std::future::ready(Ok(Vec::new())))
    }
}

/// Content that counts what the account has not read in it yet (a chat's messages from
/// others), so a row showing the block can carry the count without opening it. Where the
/// account read up to is never in the content, where others would see it, but in an owner-only
/// settings kind of the type's own (`Reads`, `KindVisibility::Owner`). The host has the type
/// pick each block's own place out of the account's layers of it, combined (`places`), and
/// counts a block with its content as the type loads it (only its first part for a type that
/// loads only that) and its place alone, again only when its head or its place moved; it keeps
/// the answer on the block's row (projects/be3/guides/blocks/host.md, "Unread counts"). Registered with the
/// type's `unread` part (`be_block_types!`).
pub trait Unread: BlockContent {
    type Reads: Layered;
    /// Where the account read one block up to: all `count_unread` reads of `Reads`. A block
    /// `places` leaves out has the default place.
    type Place: be_wasm_schema::Encode + for<'de> be_wasm_schema::Decode<'de> + Default;

    /// Each block's place in `reads`. Each block at most once, and its place the same for the
    /// same reads, since the host recounts a block when the place's bytes change.
    fn places(reads: &Self::Reads) -> Vec<(Uuid, Self::Place)>;

    /// How many of the things in this content and `log` `me` has not read, by `place`. Counted
    /// from what is loaded alone: a type that loads only its first part reads no other part for
    /// it, and a type with a signed log is handed its latest entries, at most `UNREAD_ENTRIES`
    /// (none for a type without), so a count past them is at least theirs.
    fn count_unread(&self, place: &Self::Place, log: &[LogItem], me: Uuid) -> u32;
}

/// How many of a block's latest log entries a count of what is unread is handed
/// (`Unread::count_unread`): past them, an editor shows the count as at least as many.
pub const UNREAD_ENTRIES: u32 = 100;

/// A searchable document of a block's content (`BlockContent::search_text`).
#[derive(Clone, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct SearchDocument {
    /// Stable across edits and rekeys, unlike a part's ref: a database row's id, a long text's
    /// section id, or empty for a block that is one document.
    pub key: String,
    /// The part the document's text came from, if it is one part.
    pub source: Option<PartRef>,
    /// The document's own name, such as a section's title. A block's name is indexed from
    /// the block, so a block that is one document leaves this out.
    pub name: Option<String>,
    /// None when `source` is one of the parts already indexed, whose text the index keeps.
    pub body: Option<String>,
}

impl SearchDocument {
    /// The one document of a block that is one: its whole text.
    pub fn whole(body: String) -> Self {
        Self {
            body: Some(body),
            ..Self::default()
        }
    }
}

pub fn derived_metadata<C: BlockContent>(content: &C) -> Entries {
    let mut metadata = BlockMetadata::default();
    if let Some(name) = content.name() {
        metadata.insert(&INTRINSIC_NAME, &name);
    }
    content.describe(&mut metadata);
    metadata.derived
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum ChildChange {
    Add(Uuid),
    Delete(Uuid),
    Replace { old: Uuid, new: Uuid },
    Reorder { block: Uuid, after: Option<Uuid> },
}

/// A move of blocks between containers, or into one from nowhere, or out of one to nowhere (a
/// delete). The edits it makes in each are one step of that container's history, named by `id`,
/// so undoing it in either takes the whole move back.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct BlockMove {
    pub id: Uuid,
    pub blocks: Vec<MovedBlock>,
    /// The container that listed it, none for one that lists nothing (the root, an Unfiled).
    pub from: Option<Uuid>,
    /// None for a delete.
    pub to: Option<Uuid>,
}

impl ChildChange {
    /// The block it takes out, if it takes one out.
    pub fn leaving(&self) -> Option<Uuid> {
        self.replacing().map(|(old, _)| old)
    }

    /// The block it takes out, and the one that takes its place, if one does.
    pub fn replacing(&self) -> Option<(Uuid, Option<Uuid>)> {
        match *self {
            Self::Delete(old) => Some((old, None)),
            Self::Replace { old, new } => Some((old, Some(new))),
            Self::Add(_) | Self::Reorder { .. } => None,
        }
    }

    /// Every block it names, for a scope to translate
    /// (projects/be3/guides/blocks/version_control.md).
    pub fn block_ids(&mut self) -> impl Iterator<Item = &mut Uuid> {
        let (block, other) = match self {
            Self::Add(block) | Self::Delete(block) => (block, None),
            Self::Replace { old, new } => (old, Some(new)),
            Self::Reorder { block, after } => (block, after.as_mut()),
        };
        [Some(block), other].into_iter().flatten()
    }
}

impl BlockMove {
    /// The blocks that leave a container that takes them in (`into`), which are none, or lets
    /// them go.
    pub fn leaving(&self, into: bool) -> Vec<Uuid> {
        let leaving = self.blocks.iter().filter(|_| !into);
        leaving.map(|moved| moved.block).collect()
    }

    /// The change of each of its blocks in a container that takes them in (`into`) or lets them
    /// go.
    pub fn changes(&self, into: bool) -> impl Iterator<Item = ChildChange> {
        self.blocks.iter().map(move |moved| match into {
            true => ChildChange::Add(moved.block),
            false => ChildChange::Delete(moved.block),
        })
    }

    /// `ChildChange::block_ids`, its containers among them.
    pub fn block_ids(&mut self) -> impl Iterator<Item = &mut Uuid> {
        let blocks = self.blocks.iter_mut().flat_map(|moved| {
            let parent = match &mut moved.parent {
                Some(DeletedFrom::Block(parent)) => Some(parent),
                Some(DeletedFrom::Root) | None => None,
            };
            [Some(&mut moved.block), parent].into_iter().flatten()
        });
        blocks.chain(&mut self.from).chain(&mut self.to)
    }
}

/// A block of a `BlockMove`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct MovedBlock {
    pub block: Uuid,
    /// Where the block itself was, none for a link to it, which moves without it. One that came
    /// from nowhere (just made) is as one deleted from the container it goes to.
    pub parent: Option<DeletedFrom>,
}

/// What a container's edit is to the move it belongs to (`BlockMove`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum MoveStep {
    Made,
    Undone,
    Redone,
}

/// What an entry appended to a block's signed log tells the block's other members who are not
/// connected, once the server holds it (`Along::announcement`): the text of a notification and
/// the accounts it mentions. `key` names what is announced (chat: the message), unique in the
/// block and the same each time the entry is appended again, so it is told once. `several` is
/// the text when it goes together with others of the block (an outbox drained at once), with
/// `{count}` for how many (chat: "{count} new messages").
#[derive(Clone, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Announcement {
    pub key: String,
    pub text: String,
    pub several: String,
    pub mentions: Vec<Uuid>,
}

pub trait LiveEdit: BlockContent {
    type Op: Clone + Encode + for<'a> Decode<'a> + Send + Sync + 'static;

    fn apply(&mut self, operation: &Self::Op);

    /// What `account` added to this content that `server` (the head the server last held)
    /// lacks, as the operations that would add it: how a replica opened after a restart, with
    /// commits of this device still in its outbox, shows what is still sending. What others
    /// added, which the device's commits may hold too (an owner seals what it relayed), is
    /// theirs to show. None by default, so a type that does not show sending state answers
    /// nothing.
    fn unsent_over(&self, server: &Self, account: Uuid) -> Vec<Self::Op> {
        let _ = (server, account);
        Vec::new()
    }

    /// How much of what `operation` changes this build does not read, and so leaves as it is. No
    /// default: content that wraps another's and left it out would answer that it made what it
    /// did not.
    fn locked(&self, operation: &Self::Op) -> Locked;

    /// Whether `operation` changes nothing, as all it changes is `locked`, so that it is sent
    /// nowhere.
    fn refuses(&self, operation: &Self::Op) -> bool {
        self.locked(operation) == Locked::All
    }

    /// Why this build does not read what names `block`, if such does: an operation that lets go of
    /// the block does not find it there. No default, as `locked` has none.
    fn unread_naming(&self, block: Uuid) -> Option<Misread>;

    /// Why `operations`, which take blocks in or let those of `leaving` go, cannot be made whole, if
    /// they cannot: some of what they change is `locked`, or a block that leaves would still be
    /// listed by what this build does not read (`unread_naming`). They are then not made at all, as
    /// the host goes on by the answer.
    fn refuses_child(&self, operations: &[Self::Op], leaving: &[Uuid]) -> Option<Misread>
    where
        Self: Clone,
    {
        let locked = |operation| self.locked(operation) != Locked::Nothing;
        if operations.iter().any(locked) {
            return Some(Misread::Newer);
        }
        let named = |content: &Self| {
            let blocks = leaving.iter();
            blocks
                .filter_map(|block| content.unread_naming(*block))
                .max()
        };
        named(self)?;
        let mut after = self.clone();
        for operation in operations {
            after.apply(operation);
        }
        named(&after)
    }

    fn apply_touching(&mut self, operation: &Self::Op, touched: &mut Vec<Touched>) {
        self.apply(operation);
        touched.push(Touched::Everything);
    }

    fn apply_beneath(
        &mut self,
        confirmed: &mut Self,
        operation: &Self::Op,
        local: &[Self::Op],
        touched: &mut Vec<Touched>,
    ) where
        Self: Clone,
    {
        confirmed.apply(operation);
        *self = confirmed.clone();
        for pending in local {
            self.apply(pending);
        }
        touched.push(Touched::Everything);
    }

    /// The operations that make this content follow `change` to one of its children, made as
    /// `client`, or none when the type does not take it.
    fn child_operations(&self, change: ChildChange, client: u64) -> Option<Vec<Self::Op>> {
        let _ = (change, client);
        None
    }

    fn absorb_operation(operation: &mut Self::Op, next: Self::Op) -> Option<Self::Op> {
        let _ = operation;
        Some(next)
    }

    fn encode_operation(operation: &Self::Op) -> Vec<u8> {
        be_wasm_schema::encode(operation).unwrap_or_default()
    }

    fn decode_operation(bytes: &[u8]) -> Result<Self::Op, ContentError> {
        be_wasm_schema::decode(bytes).map_err(|_| ContentError::Malformed("operation"))
    }

    // What a replica needs of content whose operations name positions, and with it a session state
    // that keeps them. None has a default: content that left one out would lose edits without a
    // word. Content whose operations name no positions says so with `names_no_positions!`.

    /// This content takes what `other` holds, as changes made to it: what names positions in
    /// it still finds them, so an operation made on it before carries over onto `other`
    /// (`carry_over`).
    fn follow(&mut self, other: &Self)
    where
        Self: Clone;

    /// An operation made on `before`, as `client` applies it to `after`: the same visible content
    /// with other positions (loaded afresh, as when a session restarts), so whatever names
    /// positions must move (a sequence edit travels as the visible splices it made). None when
    /// nothing of it is left.
    fn carry_over(
        operation: &Self::Op,
        before: &Self,
        after: &Self,
        client: u64,
    ) -> Option<Self::Op>;

    /// Whether all of `operation` does something to this content as it is, as far as the
    /// positions it names go.
    fn lands(&self, operation: &Self::Op) -> bool;

    /// Whether this content holds what `operation` names: carried over (`carry_over`) from
    /// content that lacks some of it, that part of it is lost.
    fn holds(&self, operation: &Self::Op) -> bool;

    /// Whether its operations may name positions, which its session state then keeps. One made on
    /// content whose positions are others is carried over (`carry_over`) if so, and else goes as it
    /// is.
    fn names_positions() -> bool;

    fn session_state(&self) -> Vec<u8>;

    /// What `session_state`'s bytes are, and whatever else an operation is read by, as
    /// `BlockContent::schema` says of `encode`'s: a journal is read only by a build whose formats
    /// are its writer's.
    fn session_schema() -> String;

    fn adopt_session_state(&mut self, state: &[u8]) -> Result<(), ContentError>;
}

/// In an `impl LiveEdit`, says that this build reads all of it, whatever wrote it.
#[macro_export]
macro_rules! locks_nothing {
    () => {
        fn locked(&self, _: &Self::Op) -> $crate::Locked {
            $crate::Locked::Nothing
        }

        fn unread_naming(&self, _: ::uuid::Uuid) -> Option<$crate::Misread> {
            None
        }
    };
}

/// In an `impl LiveEdit`, says that its operations name no positions: they travel unchanged onto
/// any content, and it has no session state.
#[macro_export]
macro_rules! names_no_positions {
    () => {
        fn follow(&mut self, other: &Self) {
            self.clone_from(other);
        }

        fn carry_over(
            operation: &Self::Op,
            _before: &Self,
            _after: &Self,
            _client: u64,
        ) -> Option<Self::Op> {
            Some(operation.clone())
        }

        fn lands(&self, _operation: &Self::Op) -> bool {
            true
        }

        fn holds(&self, _operation: &Self::Op) -> bool {
            true
        }

        fn names_positions() -> bool {
            false
        }

        fn session_state(&self) -> Vec<u8> {
            Vec::new()
        }

        fn session_schema() -> String {
            String::new()
        }

        fn adopt_session_state(&mut self, _state: &[u8]) -> Result<(), $crate::ContentError> {
            Ok(())
        }
    };
}

pub trait Undo: LiveEdit {
    type Step: Send + 'static;

    fn step(&self, operation: &Self::Op) -> Option<Self::Step>;

    fn absorb(previous: &mut Self::Step, next: Self::Step) -> Result<(), Self::Step> {
        let _ = previous;
        Err(next)
    }

    fn then(previous: &mut Self::Step, next: Self::Step);

    fn revert(&self, step: &Self::Step) -> Vec<Self::Op>;

    fn reapply(&self, step: &Self::Step) -> Vec<Self::Op>;

    /// `revert`, or `reapply` unless `undone`, of this container's part of the move `of`: what it
    /// takes out goes only while it is as the step left it, or stands for a block of the move and
    /// holds no other the step did not bring.
    /// What was edited since stays, beside what the other container gets, so no edit is lost.
    fn step_move(&self, step: &Self::Step, of: &BlockMove, undone: bool) -> Vec<Self::Op> {
        let _ = of;
        match undone {
            true => self.revert(step),
            false => self.reapply(step),
        }
    }
}

pub trait Merge: BlockContent {
    fn merge3(base: &Self, ours: &Self, theirs: &Self) -> MergeResult<Self>;
}

/// Reads a range of a saved part's bytes, for content that loaded only its first part
/// (`Loads::FirstPart`): the host's `read-part`.
#[derive(Clone)]
pub struct PartReader(std::rc::Rc<dyn Fn(PartRef, u64, u64) -> PartRead>);

pub type PartRead = std::pin::Pin<Box<dyn Future<Output = Result<Vec<u8>, String>>>>;

impl PartReader {
    pub fn new(read: impl Fn(PartRef, u64, u64) -> PartRead + 'static) -> Self {
        Self(std::rc::Rc::new(read))
    }

    pub fn read(&self, part: PartRef, offset: u64, length: u64) -> PartRead {
        (self.0)(part, offset, length)
    }

    /// The whole part.
    pub fn read_all(&self, part: PartRef) -> PartRead {
        self.read(part, 0, part.length())
    }
}

/// `merge3` over parts, for content that loads only its first part: each side as
/// `from_stored` decoded it from that part, reading whatever else it needs with `parts`. The
/// merged value hands back the parts it kept as they were as `Part::Reused`, so writing it
/// uploads only what the merge changed (projects/be3/guides/type_modules.md, "Merging by parts").
pub trait MergeParts: Merge {
    fn merge_parts(
        base: Self,
        ours: Self,
        theirs: Self,
        parts: PartReader,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<MergeResult<Self>, String>>>>;
}

#[cfg(test)]
mod tests;
