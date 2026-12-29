//! The files pane's rows. Each container shown (a section, an open folder, Unfiled, Recently
//! Deleted) is a memo of what it lists, in order (`Container`); the pane's rows are the
//! containers' laid end to end (`Outlined`), and each row is a memo of its own (`Tree::find`). So a
//! change to one block runs its own row, and the listing it is in only where that is ordered by
//! what changed.

use be_wasm_schema::Schema;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use be_sdk_beui::be_block::{HomeContent, SettingsContent, my_files};
use be_sdk_beui::be_block_content::metadata::{ICON, ICON_COLOR};
use be_sdk_beui::be_block_content::{BlockContent, CREATED_BY, SETTINGS, ViewStateKind};
use be_sdk_beui::be_sdk_ui::{BlockTypes, Reach, bytes_label};
use be_sdk_beui::beui::Thumbhash;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_BOXES, ICON_CLOCK, ICON_CROWN, ICON_DATABASE, ICON_INBOX, ICON_PIN,
    ICON_ROTATE_CCW_CLOCK, ICON_USERS, named,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::carrying;
use be_sdk_beui::block_tree::{BlockTree, Listed, TreeBlock, TreeEntry, TreeNode, TreeNote};
use be_sdk_beui::sections::{is_system, own_system, workspaces};
use be_sdk_beui::{
    AccessLevel, AccountRole, Arrival, BlockInfo, BlockList, BlockParent, BlockQuery, BlockSize,
    BlockSizes, Blocks, ChildOperations, Editor, Press, Recent, RoleWatch, SavedDocument,
    label_glyph, phone_layout,
};
use be_sdk_database::tags::{ShownTag, tags_of};
use uuid::Uuid;

use super::arrange::{Arrangements, Sort};
use super::ui::Carried;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub(crate) enum RowKey {
    /// "Recent": the shell's tabs shown last.
    Recent,
    /// One of them, by the view of its document shown last.
    RecentTab(Uuid),
    Block(Vec<Uuid>),
    /// "Offered to you": the blocks whose owners offered them to this account.
    Offered,
    /// A block offered to this account to own, which opens its share dialog to accept it.
    Offer(Uuid),
    Shared,
    Orphans,
    System,
    Unfiled,
    Note(Vec<Uuid>),
    SharedNote,
    OrphansNote,
    SystemNote,
    UnfiledNote,
    Pinned(Vec<Uuid>),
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
    /// What the row says below its name in place of its kind and size: in Unfiled, the app
    /// that made the block and where it is used.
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
    /// The block it is listed in.
    container: Option<Uuid>,
    /// The section it is listed at the top of, but for a workspace.
    section: Option<RowKey>,
    /// Whether what is above it is deleted.
    trashed: bool,
    open: bool,
    /// The other blocks of a tab shown last.
    with: Vec<Uuid>,
    /// What a row that shows no block says.
    note: String,
    /// The note says why something could not be listed, which the person may try again.
    failed: bool,
}

impl Outlined {
    fn block(key: RowKey, depth: usize, id: Uuid) -> Self {
        Self {
            key,
            depth,
            id: Some(id),
            container: None,
            section: None,
            trashed: false,
            open: false,
            with: Vec::new(),
            note: String::new(),
            failed: false,
        }
    }

    fn note(key: RowKey, depth: usize, note: &str) -> Self {
        Self {
            key,
            depth,
            id: None,
            container: None,
            section: None,
            trashed: false,
            open: false,
            with: Vec::new(),
            note: note.to_owned(),
            failed: false,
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
        let (label, glyph) = match self.key {
            RowKey::Recent => ("Recent", ICON_CLOCK),
            RowKey::Offered => ("Offered to you", ICON_CROWN),
            RowKey::Shared => ("Shared with me", ICON_USERS),
            RowKey::Orphans => ("Recently Deleted", ICON_ROTATE_CCW_CLOCK),
            RowKey::System => ("System", ICON_DATABASE),
            RowKey::Unfiled => ("Unfiled", ICON_INBOX),
            RowKey::Pinned(_) => {
                return Row {
                    glyph: Some(ICON_PIN),
                    ..Row::note(self.key.clone(), self.depth, "Pinned")
                };
            }
            RowKey::RecentTab(_)
            | RowKey::Block(_)
            | RowKey::Offer(_)
            | RowKey::Note(_)
            | RowKey::SharedNote
            | RowKey::OrphansNote
            | RowKey::SystemNote
            | RowKey::UnfiledNote => {
                return Row {
                    failed: self.failed,
                    ..Row::note(self.key.clone(), self.depth, &self.note)
                };
            }
        };
        Row {
            section: true,
            expandable: self.key != RowKey::Offered,
            expanded: self.open,
            glyph: Some(glyph),
            ..Row::note(self.key.clone(), self.depth, label)
        }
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
        }
    }

    pub(crate) fn is_workspace(&self) -> bool {
        self.section && self.id.is_some()
    }
}

/// Which folders and sections are open, kept in the view so the tree reopens as it was.
#[derive(Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct Opened {
    expanded: Vec<Uuid>,
    orphans: bool,
    collapsed: Vec<Uuid>,
    shared_closed: bool,
    system: bool,
    unfiled: bool,
    recent_closed: bool,
}

impl ViewStateKind for Opened {
    const ID: Uuid = Uuid::from_u128(0x6669_6c65_2d74_7265_652d_6f70_656e_0001);
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Folded {
    orphans_open: bool,
    shared_closed: bool,
    system_open: bool,
    unfiled_open: bool,
    recent_closed: bool,
}

const GRACE: Duration = Duration::from_millis(300);

/// The blocks a query finds, each read by a memo of its own (`read`, which leaves out those it
/// answers None for): a reader of the listing runs again only when one of those answers, or the
/// blocks' order, changes.
pub(crate) struct Listing<T: 'static> {
    list: BlockList,
    reads: KeyedItems<Uuid, Memo<Option<T>>>,
}

impl<T: Clone + PartialEq + 'static> Listing<T> {
    pub(crate) fn watch(
        client: &Blocks,
        query: BlockQuery,
        read: impl Fn(BlockInfo) -> Option<T> + 'static,
    ) -> Self {
        let list = client.watch(query);
        let (client, read) = (client.clone(), Rc::new(read));
        Self {
            list,
            reads: KeyedItems::new(move |id| {
                let (client, read) = (client.clone(), Rc::clone(&read));
                create_memo(move || client.info(id).and_then(|info| read(info)))
            }),
        }
    }

    pub(crate) fn read(&self) -> Ready<Vec<T>> {
        let reads = self.reads.map(self.list.ids()?);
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
            can_edit: info.access.can_edit(),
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
        let client = editor.blocks();
        let block = match query {
            BlockQuery::References(id) => Some(id),
            _ => None,
        };
        let sort = create_memo(move || match (block, query) {
            (Some(id), _) => arrangements.of(id).sort,
            // Unfiled is a flat list, newest first.
            (None, BlockQuery::Unfiled) => Sort::Created,
            (None, _) => Sort::BlockOrder,
        });
        let sizing = client.clone();
        let sizes = create_memo(move || {
            let sized = sort.get() == Sort::Size;
            sized.then(|| Sizes {
                now: sizing.watch_sizes(query),
                placed: Rc::default(),
            })
        });
        let listing = Listing::watch(&client, query, move |info| {
            let size = match sizes.get() {
                Some(sizes) => sizes.placing(info.id, pointed),
                None => Ok(0),
            };
            let types = editor.block_types();
            let key = size.map(|size| sort.get().key(&info, types.as_ref(), size));
            let shown = query != BlockQuery::Shared || !is_system(info.block_type);
            shown.then(|| key.map(|key| (key, Child::listed_in(block, &info))))
        });
        let holder = create_memo(move || {
            let info = block.and_then(|id| client.info(id));
            info.map(|info| Holder::of(editor.block_types().as_ref(), &info))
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
    now: BlockSizes,
    placed: Rc<RefCell<HashMap<Uuid, u64>>>,
}

impl PartialEq for Sizes {
    fn eq(&self, other: &Self) -> bool {
        self.now == other.now
    }
}

impl Sizes {
    /// What `id` and all below it take, loading until the host answers.
    fn of(&self, id: Uuid) -> Ready<Option<u64>> {
        Ok(self.now.of(id)?.map(|size| size.tree))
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
    system: Vec<Child>,
    /// Everything but the system blocks, which a guest is shown as shared with it.
    ordinary: Vec<Child>,
}

impl Roots {
    fn watch(editor: Editor) -> Patient<Self> {
        let listing = Listing::watch(&editor.blocks(), BlockQuery::Roots, Some);
        let host = editor.host();
        let (organization, account) = (host.organization_id(), host.account_id());
        Patient::new(move || {
            let roots = listing.read()?;
            let types = editor.block_types();
            let child = |block: &BlockInfo| Child::listed_in(None, block);
            Ok(Self {
                ordinary: roots
                    .iter()
                    .filter(|block| !is_system(block.block_type))
                    .map(child)
                    .collect(),
                system: own_system(roots.clone(), account)
                    .iter()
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

type Containers = Rc<KeyedItems<BlockQuery, Container>>;

/// The files pane's tree: its rows' places in order, and each row by its key.
#[derive(Clone, Copy)]
pub(crate) struct Tree {
    outline: Signal<Vec<Outlined>>,
    /// Each row's place, by its key.
    placed: KeyedStore<RowKey, Outlined>,
    /// The rows read, each a memo made when it is first read and let go of with its place.
    rows: Stored<(SharedScope, KeyedItems<RowKey, Memo<Option<Row>>>)>,
    roots: Patient<Roots>,
    folded: Signal<Folded>,
    expanded: Signal<HashSet<Uuid>>,
    collapsed: Signal<HashSet<Uuid>>,
    entered: Signal<Option<RowKey>>,
    /// Whether a pointer is over the files (`PointerOver`).
    under_pointer: Signal<bool>,
}

impl Tree {
    pub(crate) fn watch(editor: Editor, arrangements: Arrangements) -> Self {
        let expanded = create_signal(HashSet::<Uuid>::new());
        let collapsed = create_signal(HashSet::<Uuid>::new());
        let folded = create_signal(Folded::default());
        let entered = create_signal(None::<RowKey>);
        let under_pointer = create_signal(false);
        // Whether a row could be under a pointer, which it must not move from.
        let pointed = create_memo(move || {
            under_pointer.get()
                || !carrying::<Carried>().is_empty()
                || !carrying::<Arrival>().is_empty()
        });
        editor.view_state::<Opened>().keep(
            move |opened| {
                if let Some(opened) = opened {
                    expanded.set(opened.expanded.into_iter().collect());
                    collapsed.set(opened.collapsed.into_iter().collect());
                    folded.set(Folded {
                        orphans_open: opened.orphans,
                        shared_closed: opened.shared_closed,
                        system_open: opened.system,
                        unfiled_open: opened.unfiled,
                        recent_closed: opened.recent_closed,
                    });
                }
            },
            move || {
                let mut expanded: Vec<Uuid> = expanded.get().into_iter().collect();
                let mut collapsed: Vec<Uuid> = collapsed.get().into_iter().collect();
                let Folded {
                    orphans_open,
                    shared_closed,
                    system_open,
                    unfiled_open,
                    recent_closed,
                } = folded.get();
                expanded.sort_unstable();
                collapsed.sort_unstable();
                Opened {
                    expanded,
                    orphans: orphans_open,
                    collapsed,
                    shared_closed,
                    system: system_open,
                    unfiled: unfiled_open,
                    recent_closed,
                }
            },
        );
        let host = editor.host();
        let containers: Containers = Rc::new(KeyedItems::new(move |query| {
            Container::watch(editor, arrangements, pointed, query)
        }));
        let client = editor.blocks();
        let pins = KeyedItems::new(move |section| {
            let pinned = watch_there(client.clone());
            create_memo(move || {
                let ids = pinned_in(editor, section);
                let shown = pinned.map(ids.clone());
                ids.into_iter()
                    .zip(shown.items())
                    .filter(|(_, shown)| shown.get())
                    .map(|(id, _)| id)
                    .collect::<Vec<Uuid>>()
            })
        });
        // A guest keeps nothing of its own here but its settings: Shared with me is all its
        // files pane shows (projects/be3/decisions/a_guest_makes_only_its_own_shell.md).
        let role = editor.watch::<RoleWatch>();
        let my_files = my_files(host.organization_id(), host.account_id());

        let recent = recent_tabs(editor, pointed);
        let placed = KeyedStore::new();
        let tree = Self {
            outline: create_signal(Vec::new()),
            placed,
            rows: store((SharedScope::new(), {
                let (placed, containers) = (placed, Rc::clone(&containers));
                KeyedItems::new(move |key| {
                    watch_row(editor, arrangements, placed, Rc::clone(&containers), key)
                })
            })),
            roots: Roots::watch(editor),
            folded,
            expanded,
            collapsed,
            entered,
            under_pointer,
        };
        create_binding(move || {
            let guest = role.get() == Some(AccountRole::Guest);
            let folded = folded.get();
            let roots = tree.roots.read();
            let listed = roots.is_ok();
            let failed = roots.as_ref().err().cloned().flatten();
            let system = roots.as_ref().map(|roots| roots.system.clone());
            let system = system.map_err(Clone::clone);
            let Roots {
                workspaces,
                ordinary,
                ..
            } = roots.unwrap_or_default();
            let workspaces = match guest {
                true => Vec::new(),
                false => workspaces,
            };
            let entered = entered.get();
            let mut open = expanded.get();
            open.extend(
                match &entered {
                    Some(RowKey::Block(path)) => path.last(),
                    Some(RowKey::Pinned(path)) if path.len() > 1 => path.last(),
                    _ => None,
                }
                .filter(|id| !workspaces.contains(id)),
            );
            let shown: Vec<Uuid> = collapsed.with(|collapsed| {
                let shown = workspaces.iter().filter(|id| !collapsed.contains(id));
                shown.copied().collect()
            });
            // A local account has no server, so nothing is ever shared with it.
            let shares = guest || host.offers_share();
            let queries: HashSet<BlockQuery> = [
                Some(BlockQuery::OwnerOffers),
                shares.then_some(BlockQuery::Shared),
                (folded.unfiled_open && !guest).then_some(BlockQuery::Unfiled),
                (folded.orphans_open && !guest).then_some(BlockQuery::Detached),
            ]
            .into_iter()
            .flatten()
            .chain(
                shown
                    .iter()
                    .chain(&open)
                    .copied()
                    .map(BlockQuery::References),
            )
            .collect();
            drop(containers.map(queries.into_iter().collect()));
            let pins = pins.map(shown.clone());
            let pins: HashMap<Uuid, Memo<Vec<Uuid>>> = shown
                .into_iter()
                .zip(pins.items().iter().copied())
                .collect();
            let list = |query| {
                containers
                    .get(&query)
                    .map_or(Err(None), |container| container.children.read())
            };

            let mut outline = Outline {
                rows: Vec::new(),
                entered,
                open,
                list: &list,
            };
            outline.recent(recent.get().unwrap_or_default(), !folded.recent_closed);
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
                let unfiled_after = match workspaces.contains(&my_files) {
                    true => Some(my_files),
                    false => workspaces.last().copied(),
                };
                let unfiled = |outline: &mut Outline| {
                    outline.section(
                        [RowKey::Unfiled, RowKey::UnfiledNote],
                        folded.unfiled_open,
                        "Nothing unfiled",
                        || list(BlockQuery::Unfiled),
                    );
                };
                if listed && unfiled_after.is_none() {
                    unfiled(&mut outline);
                }
                for id in workspaces {
                    outline.workspace(id, pins.get(&id).copied());
                    if Some(id) == unfiled_after {
                        unfiled(&mut outline);
                    }
                }
            }
            outline.offers(list(BlockQuery::OwnerOffers).unwrap_or_default());
            if shares {
                outline.section(
                    [RowKey::Shared, RowKey::SharedNote],
                    !folded.shared_closed,
                    "Nothing has been shared with you",
                    || {
                        let mut shared = list(BlockQuery::Shared)?;
                        if guest {
                            // What is shared at the top shows there too, as everything else a
                            // guest reaches.
                            let held: HashSet<Uuid> = shared.iter().map(|child| child.id).collect();
                            shared.extend(
                                ordinary
                                    .into_iter()
                                    .filter(|child| !held.contains(&child.id)),
                            );
                        }
                        Ok(shared)
                    },
                );
            }
            if !guest {
                outline.section(
                    [RowKey::Orphans, RowKey::OrphansNote],
                    folded.orphans_open,
                    "Nothing here",
                    || list(BlockQuery::Detached),
                );
                outline.section(
                    [RowKey::System, RowKey::SystemNote],
                    folded.system_open,
                    "Nothing here yet",
                    || system,
                );
            }
            tree.place(outline.rows);
        });
        tree
    }

    /// Puts the rows where `outline` has them, letting go of those it has not.
    fn place(&self, outline: Vec<Outlined>) {
        self.placed
            .reconcile(outline.iter().map(|row| (row.key.clone(), row)));
        self.rows.with(|(_, rows)| {
            let keys: Vec<RowKey> = outline.iter().map(|row| row.key.clone()).collect();
            drop(rows.retain(&keys));
        });
        self.outline.set(outline);
    }

    pub(crate) fn entered(&self) -> Signal<Option<RowKey>> {
        self.entered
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

    /// Whether `key` is a workspace's own row, at the top.
    ///
    /// Its depth tells: a workspace is a block at the root, and every other section lists only
    /// blocks in another (`BlockGraph::shared`), so a workspace's key has no second row.
    fn is_workspace(&self, key: &RowKey) -> bool {
        self.placed.try_get(key).is_some_and(|place| {
            place.with_untracked(|place| place.depth == 0 && place.id.is_some())
        })
    }

    pub(crate) fn toggle(&self, key: &RowKey, expanded: bool) {
        match key {
            RowKey::Recent => self.fold(|folded| folded.recent_closed ^= true),
            RowKey::Orphans => self.fold(|folded| folded.orphans_open ^= true),
            RowKey::Shared => self.fold(|folded| folded.shared_closed ^= true),
            RowKey::System => self.fold(|folded| folded.system_open ^= true),
            RowKey::Unfiled => self.fold(|folded| folded.unfiled_open ^= true),
            RowKey::Block(path) => {
                let Some(id) = path.last().copied() else {
                    return;
                };
                let (set, held) = match self.is_workspace(key) {
                    true => (self.collapsed, expanded),
                    false => (self.expanded, !expanded),
                };
                set.update(|set| match held {
                    true => set.insert(id),
                    false => set.remove(&id),
                });
            }
            RowKey::RecentTab(_)
            | RowKey::Offered
            | RowKey::Offer(_)
            | RowKey::Note(_)
            | RowKey::SharedNote
            | RowKey::OrphansNote
            | RowKey::SystemNote
            | RowKey::UnfiledNote
            | RowKey::Pinned(_) => {}
        }
    }

    fn fold(&self, change: impl FnOnce(&mut Folded)) {
        let mut folded = self.folded.get_untracked();
        change(&mut folded);
        self.folded.set(folded);
    }

    pub(crate) fn expand(&self, ancestors: impl IntoIterator<Item = Uuid>) {
        let ancestors: Vec<_> = ancestors.into_iter().collect();
        self.expanded.update(|open| open.extend(ancestors));
    }

    pub(crate) fn show_orphans(&self) {
        self.fold(|folded| folded.orphans_open = true);
    }

    pub(crate) fn show_unfiled(&self) {
        self.fold(|folded| folded.unfiled_open = true);
    }

    pub(crate) fn reveal_system(&self, root: Option<Uuid>) {
        let held = self.roots.found.with_untracked(|roots| {
            let system = roots.iter().flat_map(|roots| &roots.system);
            system.into_iter().any(|child| Some(child.id) == root)
        });
        if held {
            self.fold(|folded| folded.system_open = true);
        }
    }
}

/// The view block of the shell the files are shown in, which keeps the tabs it showed last.
pub(crate) fn shell_view(editor: Editor) -> Option<Uuid> {
    let own = editor.blocks().info(editor.view_block()?)?;
    match own.parent {
        Some(BlockParent::Block(shell)) => Some(shell),
        _ => None,
    }
}

/// The tabs shown last. Beside a tab bar, which shows the open ones, those are the closed: the files
/// then stay as they are when a tab is opened or switched to. No row moves from under a pointer.
fn recent_tabs(editor: Editor, pointed: Memo<bool>) -> Memo<Option<Vec<Vec<SavedDocument>>>> {
    let phone = phone_layout();
    let client = editor.blocks();
    let own = editor
        .view_block()
        .map(|own| client.watch(BlockQuery::Block(own)));
    let shell = create_memo(move || {
        own.as_ref()?.ids().ok()?;
        shell_view(editor)
    });
    let there = watch_there(client);
    let read = create_memo(move || {
        let kept = editor.view_state::<Recent>().get_in(shell.get()?).ok()?;
        let kept = kept.unwrap_or_default();
        let mut tabs = match phone.get() {
            true => kept.listed(),
            false => kept.listed_closed(),
        };
        let blocks: HashSet<Uuid> = tabs.iter().flatten().map(|held| held.block).collect();
        let blocks: Vec<Uuid> = blocks.into_iter().collect();
        let shown = there.map(blocks.clone());
        let shown: HashSet<Uuid> = blocks
            .into_iter()
            .zip(shown.items())
            .filter(|(_, there)| there.get())
            .map(|(id, _)| id)
            .collect();
        for documents in &mut tabs {
            documents.retain(|held| shown.contains(&held.block));
        }
        tabs.retain(|documents| !documents.is_empty());
        Some(tabs)
    });
    create_memo(move |listed: Option<&Option<Vec<Vec<SavedDocument>>>>| {
        let listed = listed.cloned().flatten();
        listed.filter(|_| pointed.get()).or_else(|| read.get())
    })
}

/// Whether each block is known and not deleted.
fn watch_there(client: Blocks) -> KeyedItems<Uuid, Memo<bool>> {
    KeyedItems::new(move |id| {
        let listing = Listing::watch(&client, BlockQuery::Block(id), |block| {
            (!block.deleted).then_some(())
        });
        create_memo(move || listing.read().is_ok_and(|found| !found.is_empty()))
    })
}

fn pinned_in(editor: Editor, section: Uuid) -> Vec<Uuid> {
    let Some(settings) = editor.settings_block(section) else {
        return Vec::new();
    };
    let Ok(Some(home)) = editor
        .content_of::<SettingsContent>(settings)
        .read(|settings| settings.root().kind(HomeContent::CONTENT_TYPE))
    else {
        return Vec::new();
    };
    editor
        .content_of::<HomeContent>(home)
        .read(|home| home.root().pinned())
        .unwrap_or_default()
}

/// The rows' places as they are laid out, one container after another.
struct Outline<'a> {
    rows: Vec<Outlined>,
    entered: Option<RowKey>,
    /// The blocks open wherever they are.
    open: HashSet<Uuid>,
    list: &'a dyn Fn(BlockQuery) -> Found<Vec<Child>>,
}

impl Outline<'_> {
    fn push(&mut self, row: Outlined) {
        self.rows.push(row);
    }

    /// A section's heading, and what it lists while it is open.
    fn section(
        &mut self,
        [heading, note]: [RowKey; 2],
        open: bool,
        empty: &str,
        list: impl FnOnce() -> Found<Vec<Child>>,
    ) {
        self.push(Outlined {
            open,
            ..Outlined::note(heading.clone(), 0, "")
        });
        if !open {
            return;
        }
        match list() {
            Ok(blocks) if blocks.is_empty() => self.push(Outlined::note(note, 1, empty)),
            Ok(blocks) => {
                let trashed = heading == RowKey::Orphans;
                self.walk(Listed::Blocks(blocks), &[], 1, trashed, Some(heading));
            }
            Err(Some(why)) => self.push(Outlined::unlisted(note, 1, why)),
            Err(None) => {}
        }
    }

    /// A workspace, open where it is given what it pins: that, then what it holds.
    fn workspace(&mut self, id: Uuid, pinned: Option<Memo<Vec<Uuid>>>) {
        self.push(Outlined {
            open: pinned.is_some(),
            ..Outlined::block(RowKey::Block(vec![id]), 0, id)
        });
        let Some(pinned) = pinned else {
            return;
        };
        let children = (self.list)(BlockQuery::References(id));
        if children.as_ref().is_ok_and(|children| !children.is_empty()) {
            self.pinned(id, pinned.get());
        }
        self.walk(listed(children), &[id], 1, false, None);
    }

    fn pinned(&mut self, workspace: Uuid, pinned: Vec<Uuid>) {
        if pinned.is_empty() {
            return;
        }
        self.push(Outlined::note(RowKey::Pinned(vec![workspace]), 1, ""));
        for id in pinned {
            let key = RowKey::Pinned(vec![workspace, id]);
            let entered = self.entered.as_ref() == Some(&key);
            self.push(Outlined::block(key, 2, id));
            if entered {
                let children = (self.list)(BlockQuery::References(id));
                self.walk(listed(children), &[id], 3, false, None);
            }
        }
    }

    /// The tabs shown last, while there are any: each by its document shown last, with the others.
    fn recent(&mut self, tabs: Vec<Vec<SavedDocument>>, open: bool) {
        if tabs.is_empty() {
            return;
        }
        self.push(Outlined {
            open,
            ..Outlined::note(RowKey::Recent, 0, "")
        });
        for documents in tabs.into_iter().filter(|_| open) {
            let [shown, others @ ..] = &documents[..] else {
                continue;
            };
            if let Some(view) = shown.view.block() {
                self.push(Outlined {
                    with: others.iter().map(|held| held.block).collect(),
                    ..Outlined::block(RowKey::RecentTab(view), 1, shown.block)
                });
            }
        }
    }

    /// "Offered to you", while any block is: each offered block, which opens its share dialog,
    /// where its offer is accepted. It stays until accepted or withdrawn.
    fn offers(&mut self, offered: Vec<Child>) {
        if offered.is_empty() {
            return;
        }
        self.push(Outlined {
            open: true,
            ..Outlined::note(RowKey::Offered, 0, "")
        });
        for Child { id, .. } in offered {
            self.push(Outlined::block(RowKey::Offer(id), 1, id));
        }
    }

    /// The rows of `blocks`, listed in the block at the end of `under` or at the top of
    /// `section`, and below each one open what it holds.
    fn walk(
        &mut self,
        blocks: Listed<Child>,
        under: &[Uuid],
        depth: usize,
        trashed: bool,
        section: Option<RowKey>,
    ) {
        let (open, entered, list) = (&self.open, &self.entered, self.list);
        let is_entered = |path: &Vec<Uuid>| match entered {
            Some(RowKey::Block(entered)) => entered == path,
            _ => false,
        };
        let mut entries = Vec::new();
        BlockTree {
            children: &mut |row: &TreeBlock<Child>| {
                row.expanded
                    .then(|| listed(list(BlockQuery::References(row.block.id))))
            },
            open: &|row| {
                (open.contains(&row.block.id) && row.block.unfolds) || is_entered(&row.path)
            },
            shown: &|_| true,
            matches: None,
        }
        .walk_listed(blocks, under, depth, trashed, &mut entries);
        let rows = entries.into_iter().map(|entry| match entry {
            TreeEntry::Block(row) => Outlined {
                container: row.container,
                section: section.clone().filter(|_| row.container.is_none()),
                trashed: row.in_deleted,
                open: open.contains(&row.block.id),
                ..Outlined::block(RowKey::Block(row.path), row.depth, row.block.id)
            },
            TreeEntry::Note { path, depth, note } => {
                let inside = path == under || is_entered(&path);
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
    let (client, account) = (editor.blocks(), editor.host().account_id());
    let tagging = client.clone();
    let tags = KeyedItems::new(move |tag| {
        let listing = Listing::watch(&tagging, BlockQuery::Block(tag), |tag| {
            Some(ShownTag::of(&tag))
        });
        create_memo(move || listing.read().ok()?.pop())
    });
    let using = client.clone();
    let uses = KeyedItems::new(move |id| {
        let listing = Listing::watch(&using, BlockQuery::Backrefs(id), move |user| {
            let name = || user.label(editor.block_types().as_ref()).name;
            (!user.deleted && user.id != id && places(&user)).then(name)
        });
        create_memo(move || listing.read().ok())
    });
    let naming = client.clone();
    let beside = KeyedItems::new(move |id| {
        let naming = naming.clone();
        create_memo(move || {
            let info = naming.info(id)?;
            Some(info.label(editor.block_types().as_ref()).name)
        })
    });
    create_memo(move || {
        let place = placed.try_get(&key)?.get();
        let Some(id) = place.id else {
            return Some(place.row());
        };
        let info = client.info(id)?;
        let container = place
            .container
            .and_then(|container| containers.get(&BlockQuery::References(container)));
        let holder = container.and_then(|container| container.holder.get());
        let mut row = describe(editor.block_types().as_ref(), &place, &info, holder);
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
        row.can_leave =
            (row.section || place.section == Some(RowKey::Shared)) && info.author != Some(account);
        let sort = arrangements.of(id).sort;
        if matches!(place.key, RowKey::Block(_)) && sort != Sort::BlockOrder {
            // A container listed sorted keeps its own order: nothing is dropped among its children.
            row.orders_children = false;
            row.sorted = Some(sort);
        }
        let names = beside.map(place.with.clone());
        let names = names.items().iter().filter_map(|name| name.get());
        let names: Vec<String> = names.collect();
        if !names.is_empty() {
            row.detail = Some(format!("with {}", names.join(", ")));
        }
        let unfiled = (place.section == Some(RowKey::Unfiled)).then_some(id);
        if let Some(used) = uses.map(unfiled.into_iter().collect()).items().first() {
            let used = used.get();
            row.unused = used.as_ref().is_some_and(Vec::is_empty);
            row.detail = Some(unfiled_detail(info.metadata.get(&CREATED_BY), used));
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
    // A pin and an offer only point at the block: what is done with it is done where it is.
    let pointer = matches!(
        place.key,
        RowKey::Pinned(_) | RowKey::Offer(_) | RowKey::RecentTab(_)
    );
    let workspace = place.depth == 0;
    let expandable = workspace || (!pointer && !is_reference && !info.references.is_empty());
    let label = info.label(types).deleted(info.deleted && !place.trashed);
    let ordinary = label.reach == Reach::Open && !label.deleted;
    let default_glyph = label_glyph(&label);
    let (glyph, icon_color) = if ordinary {
        (
            info.metadata
                .get(&ICON)
                .and_then(|icon| named(&icon))
                .or(default_glyph),
            info.metadata
                .get(&ICON_COLOR)
                .or_else(|| types.color(info.block_type)),
        )
    } else {
        (default_glyph, None)
    };
    Row {
        key: place.key.clone(),
        id: Some(info.id),
        block_type: info.block_type,
        file_name: info.file_name(),
        glyph: glyph.or(workspace.then_some(ICON_BOXES)),
        icon_color,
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
        label: label.name,
    }
}

/// What inspecting `row` says of its block, None for a row that shows none.
pub(crate) fn inspect(editor: Editor, row: &Row) -> Option<Inspection> {
    let (client, types) = (editor.blocks(), editor.block_types());
    let block = client.info(row.id?)?;
    let parent = match block.parent {
        Some(BlockParent::Root) => "Root".to_owned(),
        Some(BlockParent::Detached) => "Recently Deleted".to_owned(),
        Some(BlockParent::Unfiled) => "Unfiled".to_owned(),
        Some(BlockParent::Block(id)) => {
            let named = client.info(id).map_or_else(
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
