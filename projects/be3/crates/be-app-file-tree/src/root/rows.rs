//! The files' rows. Each container shown (a section, an open folder, Unfiled, Recently
//! Deleted) is a memo of what it lists, in order (`Container`); the pane's rows are the
//! containers' laid end to end (`Outlined`), and each row is a memo of its own (`Tree::find`). So a
//! change to one block runs its own row, and the listing it is in only where that is ordered by
//! what changed.

use be_lib_stable_hash::{HashMap, HashSet};
use be_wasm_schema::Schema;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use be_sdk_beui::Unreadable;
use be_sdk_beui::be_block::{FilesSection, HomeContent, SettingsContent, UNFILED_TYPE};
use be_sdk_beui::be_block_content::metadata::ICON_COLOR;
use be_sdk_beui::be_block_content::{
    BlockContent, CREATED_BY, Misread, SETTINGS, ViewStateKind, unread,
};
use be_sdk_beui::be_sdk_ui::{BlockTypes, Reach, bytes_label};
use be_sdk_beui::beui::Thumbhash;
use be_sdk_beui::beui::icons::{Glyph, ICON_BOXES, ICON_FOLDER, ICON_PLUS, named};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::carrying;
use be_sdk_beui::block_menu::MenuBlock;
use be_sdk_beui::block_tree::{BlockTree, Listed, TreeBlock, TreeEntry, TreeNode, TreeNote};
use be_sdk_beui::sections::{files_section, is_system, is_workspace, workspaces};
use be_sdk_beui::{
    AccessLevel, AccountRole, Arrival, BlockInfo, BlockParent, BlockQuery, BlockSize,
    ChildOperations, Editor, EditorExt, LiveExt, Press, Recent, SavedDocument, SettingsExt,
    blocks_there, documents_there, label_glyph, phone_layout,
};
use be_sdk_database::tags::{ShownTag, tags_of};
use uuid::Uuid;

use super::arrange::{Arrangements, Sort};
use super::kept::KeptByContainer;
use super::menu::menu_block;
use super::ui::Carried;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub(crate) enum RowKey {
    /// "Recent": the shell's tabs shown last.
    Recent,
    /// One of them, by the view of its document shown last.
    RecentTab(Uuid),
    /// "Pinned": what the workspaces pin.
    Pinned,
    Pin(Uuid),
    /// "Offered to you": the blocks whose owners offered them to this account.
    Offered,
    /// A block offered to this account to own, which opens its share dialog to accept it.
    Offer(Uuid),
    /// "Places": the workspaces, then the sections.
    Places,
    Block(Vec<Uuid>),
    Section(FilesSection),
    /// What stands in place of what a block holds, or of the workspaces.
    Note(Vec<Uuid>),
    SectionNote(FilesSection),
    /// Makes a workspace.
    NewWorkspace,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) key: RowKey,
    pub(crate) id: Option<Uuid>,
    pub(crate) block_type: Uuid,
    pub(crate) label: String,
    pub(crate) file_name: Option<String>,
    pub(crate) glyph: Option<Glyph>,
    pub(crate) icon_color: Option<[u8; 3]>,
    /// A blurred picture of the block's content, which a large icon shows.
    pub(crate) thumbhash: Option<Thumbhash>,
    pub(crate) automatic: bool,
    pub(crate) depth: usize,
    pub(crate) section: bool,
    pub(crate) expandable: bool,
    pub(crate) expanded: bool,
    pub(crate) press: Press,
    pub(crate) container: Option<Uuid>,
    pub(crate) source: BlockParent,
    pub(crate) is_reference: bool,
    pub(crate) access: AccessLevel,
    pub(crate) dynamic_artifact: bool,
    pub(crate) can_add: bool,
    pub(crate) can_edit: bool,
    pub(crate) can_delete: bool,
    /// Its block is a workspace, and not linked to here (`MenuBlock::workspace`).
    pub(crate) workspace: bool,
    pub(crate) can_reorder: bool,
    pub(crate) orders_children: bool,
    pub(crate) can_leave: bool,
    pub(crate) unlink: Result<(), &'static str>,
    /// How many blocks it holds or links to.
    pub(crate) references: usize,
    /// The bytes the server keeps for the block and everything below it, which only a container
    /// sorted by size asks for.
    pub(crate) size: Option<u64>,
    pub(crate) deleted: bool,
    pub(crate) marked_deleted: bool,
    pub(crate) sets_access: bool,
    pub(crate) settings: Option<Uuid>,
    pub(crate) tags: Vec<ShownTag>,
    /// What the row says below its name in place of its kind and size: why the block can't be read,
    /// where one linked to lives, who offers it, and in Unfiled the app that made it and where it is
    /// used.
    pub(crate) detail: Option<String>,
    /// In Unfiled, a block nothing references.
    pub(crate) unused: bool,
    /// How many things in the block the account has not read (`BlockInfo::unread`): a chat's
    /// new messages, shown as a badge on the row.
    pub(crate) unread: u32,
    /// The order the block's children are sorted in, when it is not the block's own.
    pub(crate) sorted: Option<Sort>,
    /// It says why something could not be listed, with a button to try again.
    pub(crate) failed: bool,
    /// A place that opens its page and nothing below its row.
    pub(crate) flat: bool,
}

/// What the Inspect dialog says of a block, as it was when it was asked.
#[derive(Clone, PartialEq, Default)]
pub(crate) struct Inspection {
    /// The block, whose size the dialog asks for as it shows it.
    pub(crate) block: Uuid,
    pub(crate) name: String,
    pub(crate) block_type: String,
    pub(crate) author: String,
    pub(crate) parent: String,
    pub(crate) references: String,
    pub(crate) access: String,
    pub(crate) generated: String,
    pub(crate) shown_as: String,
}

/// A row's place in the tree (`Tree::outline`), which its name and size are no part of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Outlined {
    pub(crate) key: RowKey,
    pub(crate) depth: usize,
    /// The block it shows, if any.
    pub(crate) id: Option<Uuid>,
    /// It is a workspace's, in the files' own list.
    workspace: bool,
    /// The block it is listed in.
    container: Option<Uuid>,
    /// The section it is listed at the top of, but for a workspace.
    section: Option<FilesSection>,
    /// Whether what is above it is deleted.
    trashed: bool,
    open: bool,
    /// The other blocks of a tab shown last.
    with: Vec<Uuid>,
    /// What a row that shows no block says.
    note: String,
    /// The note says why something could not be listed, which the person may try again.
    failed: bool,
    /// It opens its page and nothing below its row.
    flat: bool,
    /// How many blocks a section holds, where it says so.
    count: Option<usize>,
}

impl Outlined {
    fn block(key: RowKey, depth: usize, id: Uuid) -> Self {
        Self {
            key,
            depth,
            id: Some(id),
            workspace: false,
            container: None,
            section: None,
            trashed: false,
            open: false,
            with: Vec::new(),
            note: String::new(),
            failed: false,
            flat: false,
            count: None,
        }
    }

    fn note(key: RowKey, depth: usize, note: &str) -> Self {
        Self {
            key,
            depth,
            id: None,
            workspace: false,
            container: None,
            section: None,
            trashed: false,
            open: false,
            with: Vec::new(),
            note: note.to_owned(),
            failed: false,
            flat: false,
            count: None,
        }
    }

    fn unlisted(key: RowKey, depth: usize, why: Unlisted) -> Self {
        match why {
            Unlisted::Loading => Self::note(key, depth, "Loading…"),
            Unlisted::Failed(why) => Self {
                failed: true,
                ..Self::note(key, depth, &why)
            },
        }
    }

    /// The row where it shows no block: a heading or a note.
    fn row(&self) -> Row {
        let row = |label| Row::note(self.key.clone(), self.depth, label);
        match self.key {
            RowKey::Recent | RowKey::Pinned => Row {
                section: true,
                expandable: true,
                expanded: self.open,
                ..row(match self.key {
                    RowKey::Recent => "Recent",
                    _ => "Pinned",
                })
            },
            RowKey::Offered => Row {
                section: true,
                ..row("Offered to you")
            },
            RowKey::Places => Row {
                section: true,
                ..row("Places")
            },
            RowKey::Section(section) => Row {
                section: true,
                expandable: !self.flat,
                expanded: self.open,
                flat: self.flat,
                glyph: Some(section_glyph(section)),
                detail: self.count.map(items),
                ..row(section.name())
            },
            RowKey::NewWorkspace => Row {
                glyph: Some(ICON_PLUS),
                ..row("New workspace")
            },
            RowKey::RecentTab(_)
            | RowKey::Pin(_)
            | RowKey::Block(_)
            | RowKey::Offer(_)
            | RowKey::Note(_)
            | RowKey::SectionNote(_) => Row {
                failed: self.failed,
                ..row(&self.note)
            },
        }
    }
}

fn section_glyph(section: FilesSection) -> Glyph {
    named(section.icon()).unwrap_or(ICON_FOLDER)
}

/// What lists what is in `section`.
pub(crate) fn section_query(section: FilesSection) -> BlockQuery {
    match section {
        FilesSection::Unfiled => BlockQuery::Unfiled,
        FilesSection::Shared => BlockQuery::Shared,
        FilesSection::Deleted => BlockQuery::Detached,
    }
}

/// How much something holds, in words.
pub(crate) fn items(count: usize) -> String {
    match count {
        1 => "1 item".to_owned(),
        count => format!("{count} items"),
    }
}

impl Row {
    fn note(key: RowKey, depth: usize, label: &str) -> Self {
        Self {
            key,
            id: None,
            block_type: Uuid::nil(),
            label: label.to_owned(),
            file_name: None,
            glyph: None,
            icon_color: None,
            thumbhash: None,
            automatic: true,
            depth,
            section: false,
            expandable: false,
            expanded: false,
            press: Press::Open,
            container: None,
            source: BlockParent::Root,
            is_reference: false,
            access: AccessLevel::None,
            dynamic_artifact: false,
            can_add: false,
            can_edit: false,
            can_delete: false,
            workspace: false,
            can_reorder: false,
            orders_children: false,
            can_leave: false,
            unlink: Err("Loading…"),
            references: 0,
            size: None,
            deleted: false,
            marked_deleted: false,
            sets_access: false,
            settings: None,
            tags: Vec::new(),
            detail: None,
            unused: false,
            unread: 0,
            sorted: None,
            failed: false,
            flat: false,
        }
    }

    /// Whether it only points at the block: what is done with that is done where it is.
    pub(crate) fn is_pointer(&self) -> bool {
        is_pointer(&self.key)
    }

    /// What goes into it is put in, if it shows a block.
    pub(crate) fn as_place(&self) -> Option<BlockParent> {
        let id = self.id?;
        Some(match self.block_type == UNFILED_TYPE {
            true => BlockParent::Unfiled,
            false => BlockParent::Block(id),
        })
    }

    /// Whether something is made in what it shows by its plus: a place or a folder.
    pub(crate) fn has_plus(&self) -> bool {
        match self.key {
            RowKey::Section(section) => section == FilesSection::Unfiled,
            RowKey::Block(_) => self.is_container() && self.can_add && !self.marked_deleted,
            _ => false,
        }
    }

    /// Whether a press does something with the row itself, which shows no block.
    pub(crate) fn pressed_for_itself(&self) -> bool {
        matches!(self.key, RowKey::Section(_) | RowKey::NewWorkspace)
    }

    /// Whether it is a workspace, or a section with a page of its own.
    pub(crate) fn is_place(&self) -> bool {
        self.is_workspace() || matches!(self.key, RowKey::Section(_))
    }

    pub(crate) fn is_workspace(&self) -> bool {
        self.section && self.id.is_some()
    }

    /// Whether it opens as a page of the files, having no editor of its own.
    pub(crate) fn is_container(&self) -> bool {
        self.id.is_some() && (self.is_workspace() || self.press == Press::Zoom)
    }
}

/// Which sections are open, kept in the view so the tree reopens as it was.
#[derive(Clone, Copy, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub(crate) struct Folded {
    recent_closed: bool,
    pinned_closed: bool,
    unfiled_open: bool,
    shared_closed: bool,
    deleted_open: bool,
}

impl Folded {
    fn opens(&self, section: FilesSection) -> bool {
        match section {
            FilesSection::Unfiled => self.unfiled_open,
            FilesSection::Shared => !self.shared_closed,
            FilesSection::Deleted => self.deleted_open,
        }
    }

    /// Opens or closes what the row of `key` is over.
    fn set(&mut self, key: &RowKey, open: bool) {
        match key {
            RowKey::Recent => self.recent_closed = !open,
            RowKey::Pinned => self.pinned_closed = !open,
            RowKey::Section(FilesSection::Unfiled) => self.unfiled_open = open,
            RowKey::Section(FilesSection::Shared) => self.shared_closed = !open,
            RowKey::Section(FilesSection::Deleted) => self.deleted_open = open,
            _ => {}
        }
    }
}

impl ViewStateKind for Folded {
    const ID: Uuid = Uuid::from_u128(0x6669_6c65_2d74_7265_652d_666f_6c64_0001);
}

/// Whether a block is open, kept in the view once it was opened or closed, whichever row that was
/// done on: until then a workspace is open and any other closed.
#[derive(Clone, Copy, PartialEq, Schema)]
#[schema(unfrozen)]
pub(crate) struct Opened(pub(crate) bool);

impl ViewStateKind for Opened {
    const ID: Uuid = Uuid::from_u128(0x6669_6c65_2d74_7265_652d_6f70_656e_0001);
}

const GRACE: Duration = Duration::from_millis(300);

/// The blocks a query finds, each read by a memo of its own (`read`, which leaves out those it
/// answers None for): a reader of the listing runs again only when one of those answers, or the
/// blocks' order, changes.
pub(crate) struct Listing<T: 'static> {
    ids: Memo<Ready<Vec<Uuid>>>,
    reads: KeyedItems<Uuid, Memo<Option<T>>>,
}

impl<T: Clone + PartialEq + 'static> Listing<T> {
    pub(crate) fn watch(
        editor: Editor,
        query: BlockQuery,
        read: impl Fn(BlockInfo) -> Option<T> + 'static,
    ) -> Self {
        let ids = editor.block_ids(query).signal();
        let read = Rc::new(read);
        Self {
            ids,
            reads: KeyedItems::new(move |id| {
                let read = Rc::clone(&read);
                create_memo(move || editor.info(id).get().and_then(|info| read(info)))
            }),
        }
    }

    pub(crate) fn read(&self) -> Ready<Vec<T>> {
        let reads = self.reads.map(self.ids.get()?);
        Ok(reads.items().iter().filter_map(|read| read.get()).collect())
    }
}

/// What a listing found, or what to say in its place: nothing until it has loaded for a while
/// (`GRACE`), so a quick answer never flashes a loading row, but once it failed, whose row says at
/// once that it is asked for again.
type Found<T> = Result<T, Option<Unlisted>>;

#[derive(Clone, PartialEq)]
enum Unlisted {
    Loading,
    Failed(String),
}

/// What a page has to list, which it says in the place of rows where there are none.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Standing {
    /// It loads, and has not for long.
    Waiting,
    Loading,
    Failed(String),
    Empty,
    Listed,
}

impl Standing {
    fn of(listed: &Found<Vec<Child>>) -> Self {
        match listed {
            Ok(blocks) if blocks.is_empty() => Self::Empty,
            Ok(_) => Self::Listed,
            Err(None) => Self::Waiting,
            Err(Some(Unlisted::Loading)) => Self::Loading,
            Err(Some(Unlisted::Failed(why))) => Self::Failed(why.clone()),
        }
    }
}

struct Patient<T: 'static> {
    found: Memo<Found<T>>,
    grace: Timer,
}

impl<T> Clone for Patient<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Patient<T> {}

impl<T: Clone + PartialEq + 'static> Patient<T> {
    fn new(read: impl Fn() -> Ready<T> + 'static) -> Self {
        let late = create_signal(false);
        Self {
            found: create_memo(move |before: Option<&Found<T>>| {
                let said = matches!(before, Some(Err(Some(_))));
                read().map_err(|pending| match pending {
                    Pending::Failed(error) => Some(Unlisted::Failed(error)),
                    Pending::Loading => (said || late.get()).then_some(Unlisted::Loading),
                })
            }),
            grace: create_timer(move || {
                late.set(true);
                None
            }),
        }
    }

    fn read(&self) -> Found<T> {
        let found = self.found.get();
        if matches!(found, Err(None)) {
            self.grace.start(GRACE);
        }
        found
    }
}

/// What of a listed block places the rows it shows as.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Child {
    id: Uuid,
    deleted: bool,
    /// It holds others and is no link to a block that lives elsewhere, so it opens below its row.
    unfolds: bool,
}

impl Child {
    fn listed_in(container: Option<Uuid>, info: &BlockInfo) -> Self {
        Self {
            id: info.id,
            deleted: info.deleted,
            unfolds: !is_reference(container, info) && !info.references.is_empty(),
        }
    }
}

impl TreeNode for Child {
    fn id(&self) -> Uuid {
        self.id
    }

    fn deleted(&self) -> bool {
        self.deleted
    }
}

/// What a block listing others lets be done with them.
#[derive(Clone, Copy, PartialEq)]
struct Holder {
    children: ChildOperations,
    can_edit: bool,
}

impl Holder {
    fn of(types: &dyn BlockTypes, info: &BlockInfo) -> Self {
        Self {
            children: types.child_operations(info.block_type),
            can_edit: info.can_edit(),
        }
    }

    fn adds(&self) -> bool {
        self.children.add && self.can_edit
    }

    /// Whether a block it lists may be taken out of it: deleted, moved or cut.
    fn lets_go(&self) -> bool {
        self.children.delete && self.can_edit
    }

    fn reorders(&self) -> bool {
        self.children.reorder && self.can_edit
    }

    fn unlinks(&self) -> Result<(), &'static str> {
        match (self.children.replace, self.can_edit) {
            (false, _) => Err("This container doesn't support replacing a reference"),
            (true, false) => Err("You don't have permission to edit this container"),
            (true, true) => Ok(()),
        }
    }
}

/// One container shown.
#[derive(Clone, Copy)]
struct Container {
    /// What it lists, in the order it is arranged in.
    children: Patient<Vec<Child>>,
    /// None while the block is unknown, or for a query that lists no one block's.
    holder: Memo<Option<Holder>>,
    /// What those it lists take, while it is sorted by size.
    sizes: Memo<Option<Sizes>>,
}

impl Container {
    fn watch(
        editor: Editor,
        arrangements: Arrangements,
        pointed: Memo<bool>,
        query: BlockQuery,
    ) -> Self {
        let block = match query {
            BlockQuery::References(id) => Some(id),
            _ => None,
        };
        let mut sections = FilesSection::ALL.into_iter();
        let section = sections.find(|section| section_query(*section) == query);
        let (organization, account) = (editor.organization_id(), editor.account_id());
        let listing = block.or(section.map(|section| section.block(organization, account)));
        let sort =
            create_memo(move || listing.map_or(Sort::BlockOrder, |id| arrangements.sort(id)));
        let sizes = create_memo(move || {
            let sized = sort.get() == Sort::Size;
            sized.then(|| Sizes {
                editor,
                query,
                placed: Rc::default(),
            })
        });
        let listing = Listing::watch(editor, query, move |info| {
            let size = match sizes.get() {
                Some(sizes) => sizes.placing(info.id, pointed),
                None => Ok(0),
            };
            let types = editor.block_types().get();
            let key = size.map(|size| sort.get().key(&info, types.as_ref(), size));
            let shown = query != BlockQuery::Shared || !is_system(info.block_type);
            shown.then(|| key.map(|key| (key, Child::listed_in(block, &info))))
        });
        let holder = create_memo(move || {
            let info = block.and_then(|id| editor.info(id).get());
            info.map(|info| Holder::of(editor.block_types().get().as_ref(), &info))
        });
        let last = RefCell::new(None::<Vec<Child>>);
        Self {
            children: Patient::new(move || {
                let listed: Ready<Vec<_>> = listing.read()?.into_iter().collect();
                // Until the sizes to sort by come, it stays as it was.
                if let (Err(Pending::Loading), Some(last)) = (&listed, &*last.borrow()) {
                    return Ok(last.clone());
                }
                let mut listed = listed?;
                listed.sort_by(|(left, _), (right, _)| left.cmp(right));
                let children: Vec<Child> = listed.into_iter().map(|(_, child)| child).collect();
                last.replace(Some(children.clone()));
                Ok(children)
            }),
            holder,
            sizes,
        }
    }
}

/// What the children of a container sorted by size take, and what each is placed by.
#[derive(Clone)]
struct Sizes {
    editor: Editor,
    query: BlockQuery,
    placed: Rc<RefCell<HashMap<Uuid, u64>>>,
}

impl PartialEq for Sizes {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.placed, &other.placed)
    }
}

impl Sizes {
    /// What `id` and all below it take, loading until the host answers.
    fn of(&self, id: Uuid) -> Ready<Option<u64>> {
        let size = self.editor.block_size(self.query, id).get()?;
        Ok(size.map(|size| size.tree))
    }

    /// The size `id` is placed by: the one it has, but while `pointed` the
    /// one it had, so that no row moves from under the pointer as someone types.
    fn placing(&self, id: Uuid, pointed: Memo<bool>) -> Ready<u64> {
        let now = self.of(id)?;
        let mut placed = self.placed.borrow_mut();
        Ok(match (pointed.get(), placed.get(&id), now) {
            (true, Some(was), _) => *was,
            (_, _, Some(now)) => {
                placed.insert(id, now);
                now
            }
            (_, _, None) => 0,
        })
    }
}

/// The blocks at the top of the organization, by the sections they show in.
#[derive(Clone, Debug, Default, PartialEq)]
struct Roots {
    workspaces: Vec<Uuid>,
    /// Everything but the system blocks, which a guest is shown as shared with it.
    ordinary: Vec<Child>,
}

impl Roots {
    fn watch(editor: Editor) -> Patient<Self> {
        let listing = Listing::watch(editor, BlockQuery::Roots, Some);
        let (organization, account) = (editor.organization_id(), editor.account_id());
        Patient::new(move || {
            let roots = listing.read()?;
            let types = editor.block_types().get();
            let child = |block: &BlockInfo| Child::listed_in(None, block);
            Ok(Self {
                ordinary: roots
                    .iter()
                    .filter(|block| !is_system(block.block_type))
                    .map(child)
                    .collect(),
                workspaces: workspaces(roots, organization, account, types.as_ref())
                    .iter()
                    .map(|block| block.id)
                    .collect(),
            })
        })
    }
}

/// How many of the tabs shown last Home lists, as rows or as cards: the switcher has them all.
const RECENT_ROWS: usize = 5;
const RECENT_CARDS: usize = 2;

type Containers = Rc<KeyedItems<BlockQuery, Container>>;

/// A page's tree: its rows' places in order, and each row by its key. Home, the files' own page,
/// lists what is Recent and Pinned and every place; the page of a container or a section (`root`) what
/// that holds, and watches nothing outside it. On a narrow dock the places are one row each, which
/// opens as a page, and what is Recent and Pinned shows above them (`cards`).
#[derive(Clone, Copy)]
pub(crate) struct Tree {
    editor: Editor,
    root: Option<Uuid>,
    outline: Signal<Vec<Outlined>>,
    cards: Signal<Vec<RowKey>>,
    /// The one container Home lists, as the sidebar.
    zoomed: Signal<Option<Uuid>>,
    narrow: Memo<bool>,
    /// Each row's place, by its key: those of `root` and `cards` too, which are none of the rows shown.
    placed: KeyedStore<RowKey, Outlined>,
    /// The rows read, each a memo made when it is first read and let go of with its place.
    rows: Stored<(SharedScope, KeyedItems<RowKey, Memo<Option<Row>>>)>,
    /// Only where something at the top is shown.
    roots: Option<Patient<Roots>>,
    /// What the page of a container or a section has to list.
    standing: Signal<Standing>,
    /// Whether the view is still being read, before which nothing is opened or closed.
    pub(crate) loading: Memo<bool>,
    folded: Signal<Folded>,
    opened: KeptByContainer<Opened>,
    /// Whether a pointer is over the files (`PointerOver`).
    under_pointer: Signal<bool>,
}

impl Tree {
    pub(crate) fn watch(editor: Editor, arrangements: Arrangements) -> Self {
        // The files' own view is shown as the block it is.
        let own = editor
            .view_block()
            .is_none_or(|view| view == editor.block_id());
        let root = (!own).then(|| editor.block_id());
        let opened = KeptByContainer::<Opened>::new(editor);
        let folded = create_linked_signal(move || {
            let kept = editor.view_state::<Folded>().get();
            kept.ok().flatten().unwrap_or_default()
        });
        let loading =
            create_memo(move || editor.view_state::<Folded>().get() == Err(Pending::Loading));
        let (cards, zoomed) = (create_signal(Vec::new()), create_signal(None));
        let narrow = phone_layout();
        let under_pointer = create_signal(false);
        // Whether a row could be under a pointer, which it must not move from.
        let pointed = create_memo(move || {
            under_pointer.get()
                || !carrying::<Carried>().is_empty()
                || !carrying::<Arrival>().is_empty()
        });
        let containers: Containers = Rc::new(KeyedItems::new(move |query| {
            Container::watch(editor, arrangements, pointed, query)
        }));
        let pins =
            KeyedItems::new(move |workspace| create_memo(move || pinned_in(editor, workspace)));
        let pinned_there = blocks_there(editor);
        // A guest keeps nothing of its own here but its settings: Shared with me is all its
        // files pane shows (projects/be3/decisions/a_guest_makes_only_its_own_shell.md).
        let role = editor.role().signal();
        let section = root.and_then(|root| files_section(editor, root));

        let recent = own.then(|| recent_tabs(editor, pointed));
        let placed = KeyedStore::new();
        let tree = Self {
            editor,
            root,
            outline: create_signal(Vec::new()),
            cards,
            zoomed,
            narrow,
            placed,
            rows: store((SharedScope::new(), {
                let (placed, containers) = (placed, Rc::clone(&containers));
                KeyedItems::new(move |key| {
                    watch_row(editor, arrangements, placed, Rc::clone(&containers), key)
                })
            })),
            roots: (own || section == Some(FilesSection::Shared)).then(|| Roots::watch(editor)),
            standing: create_signal(Standing::Waiting),
            loading,
            folded,
            opened,
            under_pointer,
        };
        create_binding(move || {
            let opened = opened.each();
            let open = opened.iter().filter(|(_, opened)| opened.0);
            let open: HashSet<Uuid> = open.map(|(id, _)| *id).collect();
            // Those listed, of which the ones no longer are go.
            let watched = RefCell::new(Vec::new());
            let watch = |query| {
                watched.borrow_mut().push(query);
                containers.entry(query)
            };
            let list = |query| watch(query).children.read();
            let guest = role.get() == Some(AccountRole::Guest);
            let listed_in = |section: FilesSection| {
                let mut listed = list(section_query(section))?;
                if let (true, FilesSection::Shared, Some(roots)) = (guest, section, tree.roots) {
                    // What is shared at the top shows there too, as everything else a guest
                    // reaches.
                    let held: HashSet<Uuid> = listed.iter().map(|child| child.id).collect();
                    let there = roots.read()?.ordinary.into_iter();
                    listed.extend(there.filter(|child| !held.contains(&child.id)));
                }
                Ok(listed)
            };
            if let Some(root) = root {
                // Flat: what holds others opens as a page of its own.
                let mut outline = Outline::new(HashSet::default(), &list);
                let (listed, under) = match section {
                    Some(section) => (listed_in(section), Vec::new()),
                    None => (list(BlockQuery::References(root)), vec![root]),
                };
                let trashed = match section {
                    Some(section) => section == FilesSection::Deleted,
                    None => editor.info(root).get().is_some_and(|info| info.deleted),
                };
                let standing = Standing::of(&listed);
                if standing == Standing::Listed {
                    outline.walk(self::listed(listed), &under, 0, trashed, section);
                }
                containers.retain(&watched.borrow());
                tree.place(outline);
                return tree.standing.set(standing);
            }
            let mut outline = Outline::new(open, &list);
            let narrow = narrow.get();
            if let Some(zoomed) = zoomed.get().filter(|_| !narrow) {
                outline.zoomed(zoomed);
                containers.retain(&watched.borrow());
                return tree.place(outline);
            }
            let folded = folded.get();
            let roots = tree.roots.map_or(Err(None), |roots| roots.read());
            let listed = roots.is_ok();
            let failed = roots.as_ref().err().cloned().flatten();
            let workspaces = match guest {
                true => Vec::new(),
                false => roots.unwrap_or_default().workspaces,
            };
            let opens = |id: &Uuid| !narrow && opened.get(id) != Some(&Opened(false));
            if !narrow {
                // Together, not one after the other as each turns out to be listed.
                for id in workspaces
                    .iter()
                    .filter(|id| opens(id))
                    .chain(&outline.open)
                {
                    watch(BlockQuery::References(*id));
                }
            }
            let recent = recent.and_then(|recent| recent.get()).unwrap_or_default();
            let (most, open) = match narrow {
                true => (RECENT_CARDS, true),
                false => (RECENT_ROWS, !folded.recent_closed),
            };
            outline.recent(recent.into_iter().take(most), open);
            // Each block once, whichever workspaces pin it.
            let mut pinned: Vec<Uuid> = Vec::new();
            for id in pins
                .map(workspaces.clone())
                .items()
                .iter()
                .flat_map(|pins| pins.get())
            {
                if !pinned.contains(&id) {
                    pinned.push(id);
                }
            }
            let there = pinned_there.map(pinned.clone());
            let there = there.items().iter().map(|there| there.get());
            let pinned = pinned.into_iter().zip(there.collect::<Vec<_>>());
            let pinned = pinned
                .filter_map(|(id, there)| there.then_some(id))
                .collect();
            outline.pinned(pinned, narrow || !folded.pinned_closed);
            if narrow {
                outline.cards = std::mem::take(&mut outline.rows);
            }
            outline.offers(list(BlockQuery::OwnerOffers).unwrap_or_default());
            outline.push(Outlined::note(RowKey::Places, 0, ""));
            if !guest {
                match failed {
                    Some(why) => {
                        outline.push(Outlined::unlisted(RowKey::Note(Vec::new()), 0, why));
                    }
                    None if listed && workspaces.is_empty() => outline.push(Outlined::note(
                        RowKey::Note(Vec::new()),
                        0,
                        "No workspaces yet",
                    )),
                    None => {}
                }
            }
            for id in workspaces {
                outline.workspace(id, opens(&id), narrow);
            }
            for section in FilesSection::ALL {
                // A guest is shown what is shared with it alone, and a local account has no server,
                // so nothing is ever shared with it.
                let shown = match section {
                    FilesSection::Shared => guest || editor.offers_share(),
                    FilesSection::Unfiled | FilesSection::Deleted => !guest,
                };
                if shown {
                    let list = || listed_in(section);
                    outline.section(section, folded.opens(section), narrow, list);
                }
            }
            if !guest && listed {
                outline.push(Outlined::note(RowKey::NewWorkspace, 0, ""));
            }
            containers.retain(&watched.borrow());
            tree.place(outline);
        });
        tree
    }

    /// The key of the container whose page it is.
    pub(crate) fn root(&self) -> Option<RowKey> {
        self.root.map(|root| RowKey::Block(vec![root]))
    }

    /// Puts the rows where `outline` has them, letting go of those it has not.
    fn place(&self, outline: Outline) {
        let Outline { rows, cards, .. } = outline;
        let root = self.root.map(|root| Outlined {
            open: true,
            ..Outlined::block(RowKey::Block(vec![root]), 0, root)
        });
        let placed = || root.iter().chain(&cards).chain(&rows);
        self.placed
            .reconcile(placed().map(|row| (row.key.clone(), row)));
        self.rows.with(|(_, held)| {
            let keys: Vec<RowKey> = placed().map(|row| row.key.clone()).collect();
            drop(held.retain(&keys));
        });
        let cards = cards.into_iter().map(|row| row.key).collect();
        if self.cards.with_untracked(|shown| *shown != cards) {
            self.cards.set(cards);
        }
        self.outline.set(rows);
    }

    /// The section whose page it is, if it is one's.
    pub(crate) fn section(&self) -> Option<FilesSection> {
        files_section(self.editor, self.root?)
    }

    pub(crate) fn standing(&self) -> ReadSignal<Standing> {
        self.standing.read_only()
    }

    /// Whether it is Home beside or over the tabs, a tree, and not a page among the others.
    pub(crate) fn sidebar(&self) -> bool {
        self.root.is_none() && !self.narrow.get()
    }

    /// Whether it is Home as a page among the others.
    pub(crate) fn home_page(&self) -> bool {
        self.root.is_none() && self.narrow.get()
    }

    pub(crate) fn narrow(&self) -> Memo<bool> {
        self.narrow
    }

    /// The blocks listed as Unfiled that nothing uses and the person may delete.
    pub(crate) fn unused(&self) -> Vec<MenuBlock> {
        let keys: Vec<RowKey> = self.outline.with(|outline| {
            let unfiled = Some(FilesSection::Unfiled);
            let unfiled = outline.iter().filter(|row| row.section == unfiled);
            unfiled.map(|row| row.key.clone()).collect()
        });
        let rows = keys.iter().filter_map(|key| self.find(key));
        rows.filter(|row| row.unused && row.can_delete)
            .filter_map(|row| menu_block(&row))
            .collect()
    }

    /// The rows of the tabs shown last and of the pins that Home shows as cards.
    pub(crate) fn cards(&self) -> ReadSignal<Vec<RowKey>> {
        self.cards.read_only()
    }

    /// The one container the sidebar lists, for as long as its window is open.
    pub(crate) fn zoomed(&self) -> Signal<Option<Uuid>> {
        self.zoomed
    }

    /// Shows `id` alone, opened.
    pub(crate) fn zoom(&self, id: Uuid) {
        self.opened.set(id, Opened(true));
        self.zoomed.set(Some(id));
    }

    /// Opens `parent` for what was made there to show: among all the files again, unless it has a row
    /// under the block shown alone.
    pub(crate) fn show_within(&self, parent: BlockParent) {
        let within =
            |row: &Outlined| matches!(parent, BlockParent::Block(id) if row.id == Some(id));
        if self.zoomed.with_untracked(Option::is_some)
            && !self
                .outline
                .with_untracked(|outline| outline.iter().any(within))
        {
            self.zoomed.set(None);
        }
        let parent = match parent {
            BlockParent::Block(parent) => RowKey::Block(vec![parent]),
            BlockParent::Unfiled => RowKey::Section(FilesSection::Unfiled),
            BlockParent::Root | BlockParent::Detached => return,
        };
        if self.root().as_ref() != Some(&parent) {
            self.toggle(&parent, false);
        }
    }

    pub(crate) fn under_pointer(&self) -> Signal<bool> {
        self.under_pointer
    }

    /// Where each row is, in order, which changes only when the rows are placed anew, not for a
    /// row's own change (a rename).
    pub(crate) fn outline(&self) -> ReadSignal<Vec<Outlined>> {
        self.outline.read_only()
    }

    /// The row of what `key` reads.
    pub(crate) fn row(&self, key: impl Fn() -> RowKey + 'static) -> Memo<Option<Row>> {
        let tree = *self;
        create_memo(move || tree.find(&key()))
    }

    /// Row `key`, read where it tracks: a reader runs again when that row changes, and when the
    /// rows' keys do (one comes or goes), not for another row's change.
    pub(crate) fn find(&self, key: &RowKey) -> Option<Row> {
        self.placed.keys().with(|_| ());
        if !self.placed.contains(key) {
            return None;
        }
        self.rows
            .with(|(shared, rows)| shared.run(|| rows.entry(key.clone())))
            .get()
    }

    pub(crate) fn toggle(&self, key: &RowKey, expanded: bool) {
        match key {
            RowKey::Block(path) => {
                let Some(id) = path.last().copied() else {
                    return;
                };
                self.opened.set(id, Opened(!expanded));
            }
            key => self.fold(|folded| folded.set(key, !expanded)),
        }
    }

    fn fold(&self, change: impl FnOnce(&mut Folded)) {
        if self.loading.get_untracked() {
            return;
        }
        let mut folded = self.folded.get_untracked();
        change(&mut folded);
        self.editor.view_state().set(Some(folded));
        self.folded.set(folded);
    }

    /// Opens all that the row at `path` lies in, so that it shows.
    pub(crate) fn open_to(&self, path: &[Uuid]) {
        let Some((block, above)) = path.split_last() else {
            return;
        };
        for id in above.iter().filter(|id| Some(**id) != self.root) {
            self.opened.set(*id, Opened(true));
        }
        if self.root.is_some() {
            return;
        }
        let parent = self
            .editor
            .info(*block)
            .current()
            .and_then(|info| info.parent);
        self.fold(|folded| {
            folded.deleted_open = true;
            folded.unfiled_open |= parent == Some(BlockParent::Unfiled);
        });
    }

    /// The row of the block the person is in: the way it was opened by, from the topmost block that
    /// holds that on, or from the container whose page this is.
    pub(crate) fn focused(&self) -> Memo<Option<RowKey>> {
        let (editor, page, zoomed) = (self.editor, self.root, self.zoomed);
        let outline = self.outline;
        // A section's rows are those of the blocks at its top.
        let section = self.section().is_some();
        let listed = move |id: Uuid| {
            let key = RowKey::Block(vec![id]);
            section && outline.with(|outline| outline.iter().any(|row| row.key == key))
        };
        let focused = editor.focused().signal();
        create_memo(move || {
            let (id, mut path) = focused.with(|focused| {
                let id = focused.block_id?;
                Some((id, focused.via.iter().rev().copied().collect::<Vec<Uuid>>()))
            })?;
            path.push(id);
            let root = page.or_else(|| zoomed.get());
            if let Some(root) = path.iter().position(|block| Some(*block) == root) {
                path.drain(..root);
            }
            while Some(path[0]) != root
                && !listed(path[0])
                && let Some(BlockParent::Block(above)) =
                    editor.info(path[0]).get().and_then(|info| info.parent)
                && !path.contains(&above)
                && let Some(above) = editor.info(above).get()
                && above.access.can_view()
            {
                path.insert(0, above.id);
            }
            let inside = root.is_none_or(|root| path[0] == root) || listed(path[0]);
            // A page is flat: what is in one of its rows is there by that.
            if page.is_some() {
                path.truncate(if section { 1 } else { 2 });
            }
            inside.then_some(RowKey::Block(path))
        })
    }
}

/// The view block of the shell the files are shown in, which keeps the tabs it showed last.
pub(crate) fn shell_view(editor: Editor) -> Option<Uuid> {
    let own = editor.info(editor.view_block()?).get()?;
    match own.parent {
        Some(BlockParent::Block(shell)) => Some(shell),
        _ => None,
    }
}

/// The tabs shown last. Beside a tab bar, which shows the open ones, those are the closed: the files
/// then stay as they are when a tab is opened or switched to. No row moves from under a pointer.
pub(crate) fn recent_tabs(
    editor: Editor,
    pointed: Memo<bool>,
) -> Memo<Option<Vec<Vec<SavedDocument>>>> {
    let phone = phone_layout();
    let shell = create_memo(move || shell_view(editor));
    let read = documents_there(editor, move || {
        let kept = editor.view_state::<Recent>().get_in(shell.get()?).ok()?;
        let kept = kept.unwrap_or_default();
        let open = kept.open.iter().flat_map(|tab| &tab.documents);
        let open = open.map(SavedDocument::document);
        Some(match phone.get() {
            true => kept.listed_beside([]),
            false => kept.listed_beside(open),
        })
    });
    create_memo(move |listed: Option<&Option<Vec<Vec<SavedDocument>>>>| {
        let listed = listed.cloned().flatten();
        listed.filter(|_| pointed.get()).or_else(|| read.get())
    })
}

fn pinned_in(editor: Editor, section: Uuid) -> Vec<Uuid> {
    let Some(settings) = editor.settings_block(section) else {
        return Vec::new();
    };
    let Ok(Some(home)) = editor
        .content_signal::<SettingsContent>(settings)
        .read(|settings| settings.root().kind(HomeContent::CONTENT_TYPE))
    else {
        return Vec::new();
    };
    editor
        .content_signal::<HomeContent>(home)
        .read(|home| home.root().pinned())
        .unwrap_or_default()
}

/// The rows' places as they are laid out, one container after another.
struct Outline<'a> {
    rows: Vec<Outlined>,
    cards: Vec<Outlined>,
    /// The blocks open wherever they are.
    open: HashSet<Uuid>,
    list: &'a dyn Fn(BlockQuery) -> Found<Vec<Child>>,
}

impl<'a> Outline<'a> {
    fn new(open: HashSet<Uuid>, list: &'a dyn Fn(BlockQuery) -> Found<Vec<Child>>) -> Self {
        Self {
            rows: Vec::new(),
            cards: Vec::new(),
            open,
            list,
        }
    }

    fn push(&mut self, row: Outlined) {
        self.rows.push(row);
    }

    /// A section, and below it what it lists while it is open: or, `flat`, how many blocks that is.
    fn section(
        &mut self,
        section: FilesSection,
        open: bool,
        flat: bool,
        list: impl FnOnce() -> Found<Vec<Child>>,
    ) {
        let listed = (open || flat).then(list);
        let count = listed.as_ref().filter(|_| flat);
        self.push(Outlined {
            open: open && !flat,
            flat,
            count: count.and_then(|listed| Some(listed.as_ref().ok()?.len())),
            ..Outlined::note(RowKey::Section(section), 0, "")
        });
        let Some(listed) = listed.filter(|_| !flat) else {
            return;
        };
        let note = RowKey::SectionNote(section);
        match listed {
            Ok(blocks) if blocks.is_empty() => {
                self.push(Outlined::note(note, 1, nothing_in(section)));
            }
            Ok(blocks) => {
                let trashed = section == FilesSection::Deleted;
                self.walk(Listed::Blocks(blocks), &[], 1, trashed, Some(section));
            }
            Err(Some(why)) => self.push(Outlined::unlisted(note, 1, why)),
            Err(None) => {}
        }
    }

    /// A workspace, and below it what it holds while it is open.
    fn workspace(&mut self, id: Uuid, open: bool, flat: bool) {
        self.push(Outlined {
            open,
            flat,
            workspace: true,
            ..Outlined::block(RowKey::Block(vec![id]), 0, id)
        });
        if open {
            self.holding(id);
        }
    }

    /// Container `id` alone, open.
    fn zoomed(&mut self, id: Uuid) {
        let open = self.open.contains(&id);
        self.push(Outlined {
            open,
            ..Outlined::block(RowKey::Block(vec![id]), 0, id)
        });
        if open {
            self.holding(id);
        }
    }

    /// What block `id`, at the top, holds.
    fn holding(&mut self, id: Uuid) {
        let children = (self.list)(BlockQuery::References(id));
        self.walk(listed(children), &[id], 1, false, None);
    }

    /// A section of blocks that lie elsewhere: its heading and, while it is open, its rows. One with
    /// nothing in it is not listed.
    fn pointers(&mut self, heading: RowKey, open: bool, rows: impl IntoIterator<Item = Outlined>) {
        let mut rows = rows.into_iter().peekable();
        if rows.peek().is_none() {
            return;
        }
        self.push(Outlined {
            open,
            ..Outlined::note(heading, 0, "")
        });
        if open {
            self.rows.extend(rows);
        }
    }

    fn pinned(&mut self, pinned: Vec<Uuid>, open: bool) {
        let pin = |id| Outlined::block(RowKey::Pin(id), 1, id);
        self.pointers(RowKey::Pinned, open, pinned.into_iter().map(pin));
    }

    /// The tabs shown last: each by its document shown last, with the others.
    fn recent(&mut self, tabs: impl Iterator<Item = Vec<SavedDocument>>, open: bool) {
        let rows = tabs.filter_map(|documents| {
            let (shown, others) = documents.split_first()?;
            Some(Outlined {
                with: others.iter().map(|held| held.block).collect(),
                ..Outlined::block(RowKey::RecentTab(shown.view.block()?), 1, shown.block)
            })
        });
        self.pointers(RowKey::Recent, open, rows);
    }

    /// "Offered to you", while any block is: each offered block, which opens its share dialog,
    /// where its offer is accepted. It stays until accepted or withdrawn.
    fn offers(&mut self, offered: Vec<Child>) {
        let offer = |child: Child| Outlined::block(RowKey::Offer(child.id), 1, child.id);
        self.pointers(RowKey::Offered, true, offered.into_iter().map(offer));
    }

    /// The rows of `blocks`, listed in the block at the end of `under` or at the top of
    /// `section`, and below each one open what it holds.
    fn walk(
        &mut self,
        blocks: Listed<Child>,
        under: &[Uuid],
        depth: usize,
        trashed: bool,
        section: Option<FilesSection>,
    ) {
        let (open, list) = (&self.open, self.list);
        let mut entries = Vec::new();
        BlockTree {
            children: &mut |row: &TreeBlock<Child>| {
                row.expanded
                    .then(|| listed(list(BlockQuery::References(row.block.id))))
            },
            open: &|row| open.contains(&row.block.id) && row.block.unfolds,
            shown: &|_| true,
            matches: None,
        }
        .walk_listed(blocks, under, depth, trashed, &mut entries);
        let rows = entries.into_iter().map(|entry| match entry {
            TreeEntry::Block(row) => Outlined {
                container: row.container,
                section: section.filter(|_| row.container.is_none()),
                trashed: row.in_deleted,
                open: open.contains(&row.block.id),
                ..Outlined::block(RowKey::Block(row.path), row.depth, row.block.id)
            },
            TreeEntry::Note { path, depth, note } => {
                let inside = path == under;
                let key = RowKey::Note(path);
                match note {
                    TreeNote::Failed(why) => Outlined::unlisted(key, depth, Unlisted::Failed(why)),
                    TreeNote::Loading => Outlined::unlisted(key, depth, Unlisted::Loading),
                    TreeNote::Empty if inside => Outlined::note(key, depth, "Nothing here yet"),
                    TreeNote::Empty => Outlined::note(key, depth, "No references"),
                }
            }
        });
        self.rows.extend(rows);
    }
}

/// What a container lists as the tree walks it: one still loading within its grace shows
/// nothing yet.
fn listed(found: Found<Vec<Child>>) -> Listed<Child> {
    match found {
        Ok(blocks) => Listed::Blocks(blocks),
        Err(Some(Unlisted::Failed(why))) => Listed::Failed(why),
        Err(Some(Unlisted::Loading)) => Listed::Loading,
        Err(None) => Listed::Waiting,
    }
}

/// Whether a row is a link to a block that lives elsewhere.
fn is_reference(container: Option<Uuid>, block: &BlockInfo) -> bool {
    container.is_some_and(|id| block.parent != Some(BlockParent::Block(id)))
}

/// Row `key` while it has a place: what it shows of its block, and of the few others it names (its
/// tags and, in Unfiled, where it is used), which are watched while it is read.
fn watch_row(
    editor: Editor,
    arrangements: Arrangements,
    placed: KeyedStore<RowKey, Outlined>,
    containers: Containers,
    key: RowKey,
) -> Memo<Option<Row>> {
    let account = editor.account_id();
    let tags = KeyedItems::new(move |tag| {
        let listing = Listing::watch(editor, BlockQuery::Block(tag), |tag| {
            Some(ShownTag::of(&tag))
        });
        create_memo(move || listing.read().ok()?.pop())
    });
    let uses = KeyedItems::new(move |id| {
        let listing = Listing::watch(editor, BlockQuery::Backrefs(id), move |user| {
            let name = || user.label(editor.block_types().get().as_ref()).name;
            (!user.deleted && user.id != id && places(&user)).then(name)
        });
        create_memo(move || listing.read().ok())
    });
    let named = move || {
        KeyedItems::new(move |id| {
            create_memo(move || {
                let info = editor.info(id).get()?;
                Some(info.label(editor.block_types().get().as_ref()).name)
            })
        })
    };
    let (beside, homes) = (named(), named());
    create_memo(move || {
        let place = placed.try_get(&key)?.get();
        let Some(id) = place.id else {
            let sorted = match place.key {
                RowKey::Section(section) => {
                    arrangements.sorted(section.block(editor.organization_id(), account))
                }
                _ => None,
            };
            return Some(Row {
                sorted,
                ..place.row()
            });
        };
        let info = editor.info(id).get()?;
        let container = place
            .container
            .and_then(|container| containers.get(&BlockQuery::References(container)));
        let holder = container.and_then(|container| container.holder.get());
        let mut row = describe(editor.block_types().get().as_ref(), &place, &info, holder);
        row.size = container
            .and_then(|container| container.sizes.get())
            .and_then(|sizes| sizes.of(id).ok()?);
        // Neither a workspace nor an offer says its block's tags: the menus of both set none.
        let tagged = !row.section && !matches!(place.key, RowKey::Offer(_));
        let held = tagged.then(|| tags_of(&info.metadata));
        row.tags = tags
            .map(held.unwrap_or_default())
            .items()
            .iter()
            .filter_map(|tag| tag.get())
            .collect();
        row.can_leave = (row.section || place.section == Some(FilesSection::Shared))
            && info.author != Some(account);
        let sorted = arrangements.sorted(id);
        if matches!(place.key, RowKey::Block(_)) && sorted.is_some() {
            // A container listed sorted keeps its own order: nothing is dropped among its children.
            row.orders_children = false;
            row.sorted = sorted;
        }
        // The account's own, which takes what has no place yet though it lists nothing.
        row.can_add |= info.block_type == UNFILED_TYPE;
        let names = beside.map(place.with.clone());
        let names = names.items().iter().filter_map(|name| name.get());
        let names: Vec<String> = names.collect();
        if !names.is_empty() {
            row.detail = Some(format!("with {}", names.join(", ")));
        }
        let unfiled = (place.section == Some(FilesSection::Unfiled)).then_some(id);
        if let Some(used) = uses.map(unfiled.into_iter().collect()).items().first() {
            let used = used.get();
            row.unused = used.as_ref().is_some_and(Vec::is_empty);
            row.detail = Some(unfiled_detail(info.metadata.get(&CREATED_BY), used));
        }
        let home = info.parent.and_then(BlockParent::block);
        let home = home.filter(|_| row.is_reference && !is_pointer(&place.key));
        let home = homes.map(home.into_iter().collect());
        if row.is_reference {
            let home = home.items().first().and_then(|home| home.get());
            row.detail = Some(home.map_or_else(
                || "Link".to_owned(),
                |home| format!("Link, lives in {home}"),
            ));
        }
        if let RowKey::Offer(_) = place.key {
            row.detail = Some("Offered to you".to_owned());
        }
        if let Some(trouble) = trouble(&info, row.marked_deleted) {
            row.detail = Some(trouble.to_owned());
        }
        Some(row)
    })
}

/// Whether a block that references another is a place it is used, rather than a view that
/// shows it (an open tab) or the account's own system blocks.
fn places(user: &BlockInfo) -> bool {
    user.block_type != be_sdk_beui::be_block_content::VIEW_TYPE
        && !be_sdk_beui::be_block::SYSTEM_TYPES.contains(&user.block_type)
}

fn unfiled_detail(made_by: Option<String>, used: Option<Vec<String>>) -> String {
    let used = used.map(|users| match users.is_empty() {
        true => "Not used anywhere".to_owned(),
        false => format!("Used in {}", users.join(", ")),
    });
    match (made_by, used) {
        (Some(app), Some(used)) => format!("{app} · {}", lower_first(&used)),
        (Some(app), None) => app,
        (None, Some(used)) => used,
        (None, None) => String::new(),
    }
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// What `section` says while it lists nothing.
pub(crate) fn nothing_in(section: FilesSection) -> &'static str {
    match section {
        FilesSection::Unfiled => "Nothing unfiled",
        FilesSection::Shared => "Nothing has been shared with you",
        FilesSection::Deleted => "Nothing deleted",
    }
}

/// Whether the row of `key` is a pin, an offer or a tab shown lately.
fn is_pointer(key: &RowKey) -> bool {
    matches!(
        key,
        RowKey::Pin(_) | RowKey::Offer(_) | RowKey::RecentTab(_)
    )
}

/// Why a block can't be opened, or not all of it, as its row says.
fn trouble(info: &BlockInfo, deleted: bool) -> Option<&'static str> {
    if deleted {
        return Some("Link to a deleted block");
    }
    match info.reach() {
        Reach::Locked => return Some("Waiting for its key"),
        Reach::NoAccess => return Some("Ask whoever shared it"),
        Reach::Open => {}
    }
    match info.unreadable {
        Some(Unreadable::Damaged | Unreadable::Gone) => Some("Damaged, can't be read"),
        Some(Unreadable::PartDamaged) => Some("Part of it is damaged"),
        Some(Unreadable::PartNewer) => Some(unread(Misread::Newer)),
        None => info.out_of_reach.then_some(OFFLINE),
    }
}

/// Said of what is not on this device while that is offline.
pub(crate) const OFFLINE: &str = "You need an internet connection";

/// The row of block `info` at `place`, listed in `holder` if in a block.
fn describe(
    types: &dyn BlockTypes,
    place: &Outlined,
    info: &BlockInfo,
    holder: Option<Holder>,
) -> Row {
    let own = Holder::of(types, info);
    let is_reference = is_reference(place.container, info);
    let source = match (place.container, info.parent) {
        (Some(container), _) => BlockParent::Block(container),
        (None, Some(BlockParent::Detached)) => BlockParent::Detached,
        (None, Some(BlockParent::Unfiled)) => BlockParent::Unfiled,
        (None, Some(BlockParent::Root | BlockParent::Block(_)) | None) => BlockParent::Root,
    };
    let lets_go = match place.container {
        Some(_) => holder.is_some_and(|holder| holder.lets_go()),
        None => source != BlockParent::Detached,
    };
    let pointer = is_pointer(&place.key);
    let workspace = place.workspace;
    let expandable =
        !place.flat && (workspace || (!pointer && !is_reference && !info.references.is_empty()));
    let label = info.label(types).deleted(info.deleted && !place.trashed);
    let ordinary = label.reach == Reach::Open && !label.deleted;
    let glyph = label_glyph(&label);
    let icon_color = ordinary.then(|| {
        let chosen = info.metadata.get(&ICON_COLOR);
        chosen.or_else(|| types.color(info.block_type))
    });
    Row {
        key: place.key.clone(),
        id: Some(info.id),
        block_type: info.block_type,
        file_name: info.file_name(),
        glyph: glyph.or(workspace.then_some(ICON_BOXES)),
        icon_color: icon_color.flatten(),
        thumbhash: info
            .thumbhash()
            .filter(|_| ordinary)
            .map(|thumbhash| Thumbhash {
                hash: thumbhash.hash,
                width: thumbhash.width,
                height: thumbhash.height,
            }),
        automatic: label.automatic,
        depth: place.depth,
        section: workspace,
        expandable,
        expanded: expandable && place.open,
        press: types.press(info.block_type),
        container: place.container,
        source,
        is_reference,
        access: info.access,
        dynamic_artifact: info.is_artifact(),
        can_add: own.adds(),
        can_edit: own.can_edit,
        can_delete: !pointer && lets_go && (is_reference || own.can_edit),
        workspace: !is_reference && is_workspace(info),
        can_reorder: !place.trashed && holder.is_some_and(|holder| holder.reorders()),
        orders_children: !place.trashed && own.reorders(),
        can_leave: false,
        unlink: holder.map_or(Err("Loading…"), |holder| holder.unlinks()),
        references: info.references.len(),
        size: None,
        deleted: info.deleted,
        marked_deleted: label.deleted,
        sets_access: ordinary && info.sets_access,
        settings: info
            .metadata
            .get(&SETTINGS)
            .map(|settings| settings.0)
            .filter(|_| ordinary && info.access.can_view()),
        tags: Vec::new(),
        detail: None,
        unused: false,
        unread: match ordinary {
            true => info.unread,
            false => 0,
        },
        sorted: None,
        failed: false,
        flat: place.flat,
        label: label.name,
    }
}

/// What inspecting `row` says of its block, None for a row that shows none.
pub(crate) fn inspect(editor: Editor, row: &Row) -> Option<Inspection> {
    let types = editor.block_types().get();
    let block = editor.info(row.id?).get()?;
    let parent = match block.parent {
        Some(BlockParent::Root) => "Root".to_owned(),
        Some(BlockParent::Detached) => "Recently Deleted".to_owned(),
        Some(BlockParent::Unfiled) => "Unfiled".to_owned(),
        Some(BlockParent::Block(id)) => {
            let named = editor.info(id).get().map_or_else(
                || id.to_string(),
                |parent| format!("{} ({id})", parent.label(types.as_ref()).name),
            );
            match block.deleted {
                true => format!("{named}, in Recently Deleted"),
                false => named,
            }
        }
        None => "Unknown".to_owned(),
    };
    let author = match block.author.filter(|author| !author.is_nil()) {
        Some(author) => author.to_string(),
        None => "Unknown".to_owned(),
    };
    let generated = block.artifact().map_or_else(
        || "No".to_owned(),
        |artifact| format!("From {}", type_name(types.as_ref(), artifact.source_type)),
    );
    Some(Inspection {
        block: block.id,
        name: match block.named_by_hand() {
            true => row.label.clone(),
            false => format!("{} (automatic)", row.label),
        },
        block_type: type_name(types.as_ref(), block.block_type),
        author,
        parent,
        references: block.references.len().to_string(),
        access: access_name(block.access).to_owned(),
        generated,
        shown_as: match row.is_reference {
            true => "A link to a block that lives elsewhere".to_owned(),
            false => "The block itself".to_owned(),
        },
    })
}

/// What a block takes, as the Inspect dialog says it.
pub(crate) fn size_label(size: BlockSize) -> String {
    match size.tree == size.own {
        true => bytes_label(size.own),
        false => format!(
            "{} with what is inside, {} itself",
            bytes_label(size.tree),
            bytes_label(size.own)
        ),
    }
}

fn type_name(types: &dyn BlockTypes, block_type: Uuid) -> String {
    match types.display_name(block_type) {
        Some(name) => format!("{name} ({block_type})"),
        None => block_type.to_string(),
    }
}

pub(crate) fn access_name(access: AccessLevel) -> &'static str {
    match access {
        AccessLevel::Manage => "Can manage",
        AccessLevel::Edit => "Can edit",
        AccessLevel::View => "Can view",
        AccessLevel::Join => "Can join",
        AccessLevel::KnowExists => "Can see that it exists",
        AccessLevel::None => "None",
    }
}

pub(crate) fn access_hint(access: AccessLevel) -> &'static str {
    match access {
        AccessLevel::Manage | AccessLevel::Edit => "",
        AccessLevel::View => "You can view this block, but not change it.",
        AccessLevel::Join => "You can join whoever hosts this block, but not read what it holds.",
        AccessLevel::KnowExists | AccessLevel::None => {
            "You can see that this block exists, but not open it."
        }
    }
}

pub(crate) fn access_marker(access: AccessLevel) -> Option<Glyph> {
    match access {
        AccessLevel::Manage | AccessLevel::Edit => None,
        AccessLevel::View => Some(be_sdk_beui::beui::icons::ICON_EYE),
        // It opens, as a Join member: what it shows the host tells it.
        AccessLevel::Join => Some(be_sdk_beui::beui::icons::ICON_LOG_IN),
        AccessLevel::KnowExists | AccessLevel::None => Some(be_sdk_beui::beui::icons::ICON_LOCK),
    }
}

#[cfg(test)]
mod tests;
