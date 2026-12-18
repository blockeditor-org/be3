use be_sdk_beui::be_block_content::ViewStateKind;
use be_sdk_beui::be_sdk_ui::bytes_label;
use be_sdk_beui::beui::Thumbhash;
use be_sdk_beui::beui::icons::Glyph;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use be_sdk_beui::Press;
use be_sdk_beui::be_block::{HomeContent, SettingsContent};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::be_block_content::metadata::ICON_COLOR;
use be_sdk_beui::be_block_content::{CREATED_BY, SETTINGS};
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::beui::icons::{
    ICON_BOXES, ICON_CROWN, ICON_DATABASE, ICON_INBOX, ICON_PIN, ICON_ROTATE_CCW_CLOCK, ICON_USERS,
    named,
};
use be_sdk_beui::beui::reactive::*;
pub(crate) use be_sdk_beui::block_menu::can_move_out_of;
use be_sdk_beui::block_tree::{BlockTree, Listed, TreeBlock, TreeEntry, TreeNote};
pub(crate) use be_sdk_beui::sections::{own_system, shared_with_me, workspaces};
use be_sdk_beui::{AccessLevel, BlockInfo, BlockList, BlockParent, BlockQuery, Blocks};
use be_sdk_beui::{Editor, label_glyph};
use be_sdk_database::tags::{ShownTag, tags_of};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::arrange::{Arrangements, Sort};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub(crate) enum RowKey {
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
    pub(crate) parent: Option<BlockParent>,
    pub(crate) can_add: bool,
    pub(crate) can_edit: bool,
    pub(crate) can_delete: bool,
    pub(crate) can_reorder: bool,
    pub(crate) orders_children: bool,
    pub(crate) can_leave: bool,
    pub(crate) unlink: Result<(), &'static str>,
    pub(crate) inspection: Option<Inspection>,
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
}

#[derive(Clone, PartialEq, Default)]
pub(crate) struct Inspection {
    pub(crate) name: String,
    pub(crate) id: String,
    pub(crate) block_type: String,
    pub(crate) author: String,
    pub(crate) parent: String,
    pub(crate) references: String,
    pub(crate) access: String,
    pub(crate) generated: String,
    pub(crate) shown_as: String,
    /// The bytes the server keeps for the block and everything below it.
    pub(crate) size: String,
    /// What `size` says on a row, empty for a block that holds nothing yet.
    pub(crate) tree_size: String,
}

/// A row's place in the tree (`Tree::outline`): its key, its depth, and the block it shows, if
/// any.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Outlined {
    pub(crate) key: RowKey,
    pub(crate) depth: usize,
    pub(crate) id: Option<Uuid>,
}

impl Outlined {
    fn of(row: &Row) -> Self {
        Self {
            key: row.key.clone(),
            depth: row.depth,
            id: row.id,
        }
    }
}

impl Row {
    pub(crate) fn note(path: Vec<Uuid>, depth: usize, label: &str) -> Self {
        Self::note_at(RowKey::Note(path), depth, label)
    }

    pub(crate) fn note_at(key: RowKey, depth: usize, label: &str) -> Self {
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
            parent: None,
            can_add: false,
            can_edit: false,
            can_delete: false,
            can_reorder: false,
            orders_children: false,
            can_leave: false,
            unlink: Err("Loading…"),
            inspection: None,
            deleted: false,
            marked_deleted: false,
            sets_access: false,
            settings: None,
            tags: Vec::new(),
            detail: None,
            unused: false,
            unread: 0,
            sorted: None,
        }
    }

    pub(crate) fn is_workspace(&self) -> bool {
        self.section && self.id.is_some()
    }
}

/// Which folders and sections are open, kept in the view so the tree reopens as it was.
#[derive(Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct Opened {
    expanded: Vec<Uuid>,
    orphans: bool,
    collapsed: Vec<Uuid>,
    shared_closed: bool,
    system: bool,
    unfiled: bool,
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
}

const GRACE: Duration = Duration::from_millis(300);

struct Listing {
    list: Rc<BlockList>,
    since: Instant,
}

impl Listing {
    fn watch(client: &Blocks, query: BlockQuery) -> Self {
        Self {
            list: Rc::new(client.watch(query)),
            since: now(),
        }
    }
}

#[derive(Clone, Copy)]
struct Clock {
    now: Instant,
    due: Option<Instant>,
}

impl Clock {
    /// The blocks `listing` lists, the build running again when they or their order change, or
    /// what `reads` says of a block (`Shapes`).
    fn children(
        &mut self,
        listing: &Listing,
        shapes: &mut Shapes,
        reads: Reads,
    ) -> Result<Vec<BlockInfo>, Option<String>> {
        let read = listing
            .list
            .ids()
            .and_then(|_| untrack(|| listing.list.read()));
        // Each block as the graph holds it now, which `Shapes` watches, the listing's copy only
        // while the graph has none.
        let listed = self.settled(listing, read).map(|blocks| {
            blocks
                .into_iter()
                .map(|block| untrack(|| shapes.client.info(block.id)).unwrap_or(block))
                .collect::<Vec<_>>()
        });
        for block in listed.iter().flatten() {
            shapes.track(block.id, reads);
        }
        listed
    }

    fn settled(
        &mut self,
        listing: &Listing,
        read: Ready<Vec<BlockInfo>>,
    ) -> Result<Vec<BlockInfo>, Option<String>> {
        match read {
            Ok(blocks) => Ok(blocks),
            Err(Pending::Failed(error)) => Err(Some(error)),
            Err(Pending::Loading) if self.now >= listing.since + GRACE => {
                Err(Some("Loading…".to_owned()))
            }
            Err(Pending::Loading) => {
                let due = listing.since + GRACE;
                self.due = Some(self.due.map_or(due, |held| held.min(due)));
                Err(None)
            }
        }
    }
}

#[derive(Default)]
struct Watched {
    expanded: HashMap<Uuid, Listing>,
    sections: HashMap<Uuid, Listing>,
    orphans: Option<Listing>,
    unfiled: Option<Listing>,
    used_by: HashMap<Uuid, Listing>,
    block_types: HashMap<Uuid, Uuid>,
    workspaces: HashSet<Uuid>,
    system: HashSet<Uuid>,
    shown: HashMap<Uuid, Listing>,
}

#[derive(Clone, Copy)]
pub(crate) struct Tree {
    inner: Stored<Inner>,
    rows: Memo<Vec<Row>>,
    keyed: Keyed,
    outline: Signal<Vec<Outlined>>,
    folded: Signal<Folded>,
    expanded: Signal<HashSet<Uuid>>,
    collapsed: Signal<HashSet<Uuid>>,
    remembered: Trigger,
    entered: Signal<Option<RowKey>>,
}

struct Inner {
    watched: Rc<RefCell<Watched>>,
}

/// Each row by its key, written only where that row changed, so a row's or tile's readers run
/// again for their own row's change and not every other row's (projects/be3/plans/file_tree_rows_by_key.md).
/// A build reconciles it, which forgets the keys no row has any more.
type Keyed = KeyedStore<RowKey, Row>;

/// How much of a listed block the build reads, which a change to runs it again.
#[derive(Clone, Copy, PartialEq)]
enum Reads {
    /// Its shape (`shape_of`): where it is and what it is, not its name or sizes.
    Shape,
    /// Its shape and its name (`named_shape_of`): a container sorted by name or kind, and the
    /// listings whose rows the build names or orders by name (the sections, pins, tags).
    Named,
    /// All of it: a container sorted by size, which every edit inside a child changes.
    Whole,
}

impl Reads {
    /// What a container listed in `sort` reads of its children.
    fn sorted(sort: Option<&Sort>) -> Self {
        match sort {
            None | Some(Sort::BlockOrder | Sort::Created) => Self::Shape,
            Some(Sort::Name | Sort::Kind) => Self::Named,
            Some(Sort::Size) => Self::Whole,
        }
    }
}

/// What of a block shapes the tree (`shape_of`): its info but its name and sizes, which change as
/// a text's title is typed and which no row's place depends on. A container's sizes change with
/// every edit inside it.
fn shape_of(info: BlockInfo) -> BlockInfo {
    let mut shape = named_shape_of(info);
    shape.metadata.remove(&be_sdk_beui::be_block_content::NAME);
    shape
        .metadata
        .remove(&be_sdk_beui::be_block_content::INTRINSIC_NAME);
    shape
}

/// What of a block shapes a listing sorted by name, or one whose order follows names (the
/// sections): its shape and its name.
fn named_shape_of(info: BlockInfo) -> BlockInfo {
    let mut shape = info;
    shape.size = 0;
    shape.tree_size = 0;
    shape
}

/// The blocks a build placed rows for, each watched apart from its listing: the build runs again
/// when a block's shape changes (`shape_of`), and a change to its name or sizes alone sets only
/// its own rows (`patch`), so a rename runs no other row (projects/be3/plans/file_tree_rows_by_key.md).
struct Shapes {
    /// The tree's scope, which each block's watch is a child of, so it outlives the build that
    /// made it.
    owner: ScopeContext,
    client: Blocks,
    host: be_sdk_beui::EditorHost,
    keyed: Keyed,
    /// The rows each block shows as, by key, as the last build placed them.
    placed: Rc<RefCell<Placed>>,
    held: HashMap<Uuid, Shaped>,
    /// The blocks this build watched, which `finish` keeps.
    seen: HashSet<Uuid>,
    editor: Editor,
    /// What each shown section pins, as a memo: reading its settings reads its blocks' info
    /// whole, its sizes too, which every edit inside it changes.
    pins: HashMap<Uuid, (Scope, Memo<Vec<Uuid>>)>,
}

/// Where the last build placed each block's rows (`Shapes::finish`).
#[derive(Default)]
struct Placed {
    /// The rows that show it.
    rows: HashMap<Uuid, Vec<RowKey>>,
    /// The rows whose inspection names it, by its label, as their parent.
    children: HashMap<Uuid, Vec<RowKey>>,
}

struct Shaped {
    _scope: Scope,
    shape: Memo<Option<BlockInfo>>,
    named: Memo<Option<BlockInfo>>,
}

impl Shapes {
    /// Watches block `id` for the build reading it, as much of it as `reads` says.
    fn track(&mut self, id: Uuid, reads: Reads) {
        self.seen.insert(id);
        if !self.held.contains_key(&id) {
            let Some(scope) = self.owner.child() else {
                return;
            };
            let (client, host) = (self.client.clone(), self.host.clone());
            let (keyed, placed) = (self.keyed, Rc::clone(&self.placed));
            let (shape, named) = scope.run(|| {
                let reading = client.clone();
                let shape = create_memo(move || reading.info(id).map(shape_of));
                let reading = client.clone();
                let named = create_memo(move || reading.info(id).map(named_shape_of));
                // Its first run is in the build that placed its rows, which describes them anew.
                let mut first = true;
                create_binding(move || {
                    let info = client.info(id);
                    if let Some(info) = info.filter(|_| !std::mem::take(&mut first)) {
                        untrack(|| patch(keyed, &placed, &info, host.block_types().as_ref()));
                    }
                });
                (shape, named)
            });
            self.held.insert(
                id,
                Shaped {
                    _scope: scope,
                    shape,
                    named,
                },
            );
        }
        match (reads, self.held.get(&id)) {
            (Reads::Whole, _) => {
                self.client.info(id);
            }
            (Reads::Named, Some(shaped)) => shaped.named.with(|_| ()),
            (Reads::Shape, Some(shaped)) => shaped.shape.with(|_| ()),
            (_, None) => {}
        }
    }

    /// What `section` pins (`pinned_in`), the build running again only when that changes.
    fn pinned(&mut self, section: Uuid) -> Vec<Uuid> {
        if !self.pins.contains_key(&section) {
            let Some(scope) = self.owner.child() else {
                return Vec::new();
            };
            let editor = self.editor;
            let pinned = scope.run(|| create_memo(move || pinned_in(editor, section)));
            self.pins.insert(section, (scope, pinned));
        }
        self.pins
            .get(&section)
            .map(|(_, pinned)| pinned.get())
            .unwrap_or_default()
    }

    /// Lets go of the blocks this build did not watch, and notes where `rows` places each block.
    fn finish(&mut self, rows: &[Row]) {
        let seen = std::mem::take(&mut self.seen);
        self.held.retain(|id, _| seen.contains(id));
        let mut placed = Placed::default();
        for row in rows {
            if let Some(id) = row.id {
                placed.rows.entry(id).or_default().push(row.key.clone());
            }
            // A row placed before its parent's names the parent by id alone (`describe`'s
            // `described`), which no rename of it changes.
            if let (Some(BlockParent::Block(parent)), Some(inspection)) =
                (row.parent, &row.inspection)
                && !inspection.parent.starts_with(&parent.to_string())
            {
                placed
                    .children
                    .entry(parent)
                    .or_default()
                    .push(row.key.clone());
            }
        }
        *self.placed.borrow_mut() = placed;
    }
}

/// Sets what `info`'s name and sizes show in each of its rows (`Shapes`): its label, file name
/// and what inspecting it says of them.
fn patch(keyed: Keyed, placed: &RefCell<Placed>, info: &BlockInfo, types: &dyn BlockTypes) {
    let (keys, children) = {
        let placed = placed.borrow();
        (
            placed.rows.get(&info.id).cloned().unwrap_or_default(),
            placed.children.get(&info.id).cloned().unwrap_or_default(),
        )
    };
    // The label the first of its rows shows, as `describe` names a parent by, and whether it
    // changed: its sizes change with every edit inside it, which its children's rows show nothing of.
    let mut named = None;
    let mut renamed = false;
    for key in keys {
        keyed.update(&key, |row| {
            if row.id != Some(info.id) {
                return;
            }
            derived();
            let label = info.label(types).deleted(row.marked_deleted);
            row.file_name = info.file_name();
            row.automatic = label.automatic;
            if let Some(inspection) = &mut row.inspection {
                inspection.name = inspected_name(info, &label.name);
                inspection.size = inspected_size(info);
                inspection.tree_size = inspected_tree_size(info);
            }
            renamed |= row.label != label.name;
            named.get_or_insert_with(|| label.name.clone());
            row.label = label.name;
        });
    }
    // Each child's inspection names its parent by the label its parent's row shows.
    let Some(named) = named.filter(|_| renamed) else {
        return;
    };
    for key in children {
        keyed.update(&key, |row| {
            if let Some(inspection) = &mut row.inspection {
                derived();
                inspection.parent = parent_named(&named, info.id, row.deleted);
            }
        });
    }
}

/// What inspecting a block says of its parent `id`, whose row is labelled `label`: in Recently
/// Deleted too when the block is `deleted`.
fn parent_named(label: &str, id: Uuid, deleted: bool) -> String {
    let named = format!("{label} ({id})");
    match deleted {
        true => format!("{named}, in Recently Deleted"),
        false => named,
    }
}

impl Tree {
    pub(crate) fn watch(editor: Editor, arrangements: Arrangements) -> Self {
        let sorts = arrangements.sorts();
        let client = editor.blocks();
        let roots = Listing::watch(&client, BlockQuery::Roots);
        let shared = Listing::watch(&client, BlockQuery::Shared);
        let offers = Listing::watch(&client, BlockQuery::OwnerOffers);
        let watched = Rc::new(RefCell::new(Watched::default()));
        let keyed: Keyed = KeyedStore::new();
        let shaping = Rc::new(RefCell::new(Shapes {
            owner: owner_scope().expect("the files pane's tree is made in a scope"),
            client: client.clone(),
            host: editor.host(),
            keyed,
            placed: Rc::default(),
            held: HashMap::new(),
            seen: HashSet::new(),
            editor,
            pins: HashMap::new(),
        }));
        let expanded = create_signal(HashSet::<Uuid>::new());
        let collapsed = create_signal(HashSet::<Uuid>::new());
        let folded = create_signal(Folded::default());
        let outline = create_signal(Vec::<Outlined>::new());
        let remembered = create_trigger();
        let entered = create_signal(None::<RowKey>);
        let tick = create_trigger();
        let timer = create_timer(move || {
            tick.notify();
            None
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
                }
            },
        );

        // A guest keeps nothing of its own here but its settings: Shared with me is all its
        // files pane shows (projects/be3/decisions/a_guest_makes_only_its_own_shell.md).
        let role = editor.watch::<be_sdk_beui::RoleWatch>();
        let build = Rc::clone(&watched);
        let host = editor.host();
        let building = client.clone();
        create_binding(move || {
            remembered.track();
            tick.track();
            let arranged = sorts.get();
            let mut watched = build.borrow_mut();
            let mut shapes = shaping.borrow_mut();
            let open = expanded.get();
            let collapsed = collapsed.get();
            let Folded {
                orphans_open: showing,
                shared_closed,
                system_open,
                unfiled_open,
            } = folded.get();
            let inside = entered.get();
            let inside = match &inside {
                Some(RowKey::Block(path)) => path.last().copied(),
                Some(RowKey::Pinned(path)) if path.len() > 1 => path.last().copied(),
                _ => None,
            }
            .filter(|id| !watched.workspaces.contains(id));
            watched
                .expanded
                .retain(|id, _| open.contains(id) || inside == Some(*id));
            for id in open.iter().chain(&inside) {
                watched
                    .expanded
                    .entry(*id)
                    .or_insert_with(|| Listing::watch(&building, BlockQuery::References(*id)));
            }
            if showing && watched.orphans.is_none() {
                watched.orphans = Some(Listing::watch(&building, BlockQuery::Detached));
            }
            if !showing {
                watched.orphans = None;
            }

            let types = host.block_types();
            let mut clock = Clock {
                now: now(),
                due: None,
            };
            let listed = clock.children(&roots, &mut shapes, Reads::Named);
            let roots_listed = listed.is_ok();
            let held = listed.clone().unwrap_or_default();
            let sections = workspaces(
                held.clone(),
                host.organization_id(),
                host.account_id(),
                types.as_ref(),
            );
            let system = listed
                .as_ref()
                .map(|_| own_system(held.clone(), host.account_id()))
                .map_err(Clone::clone);
            let guest = role.get() == Some(be_sdk_beui::AccountRole::Guest);
            let loose =
                clock
                    .children(&shared, &mut shapes, Reads::Named)
                    .map(|shared| match guest {
                        // What is shared at the top shows there too, as everything else a guest reaches.
                        true => {
                            let mut all = shared;
                            all.extend(
                                held.iter()
                                    .filter(|block| all.iter().all(|shared| shared.id != block.id))
                                    .cloned()
                                    .collect::<Vec<_>>(),
                            );
                            shared_with_me(all)
                        }
                        false => shared_with_me(shared),
                    });
            let offered = clock
                .children(&offers, &mut shapes, Reads::Named)
                .unwrap_or_default();
            if guest {
                let mut builder = Builder {
                    account: host.account_id(),
                    client: &building,
                    types: types.as_ref(),
                    watched: &mut watched,
                    clock,
                    rows: Vec::new(),
                    pinned: HashMap::new(),
                    seen: HashSet::new(),
                    used: HashSet::new(),
                    entered: entered.get(),
                    arranged,
                    shapes: &mut shapes,
                    labels: HashMap::new(),
                    labelled: 0,
                };
                builder.push_offers(offered);
                builder.push_shared(loose, !shared_closed);
                let (built, due) = builder.finish();
                watched.sections.clear();
                watched.workspaces.clear();
                watched.unfiled = None;
                watched.orphans = None;
                drop(watched);
                shapes.finish(&built);
                drop(shapes);
                if let Some(due) = due {
                    timer.start(due.saturating_duration_since(clock.now));
                }
                keyed.reconcile(built.iter().map(|row| (row.key.clone(), row)));
                outline.set(built.iter().map(Outlined::of).collect());
                return;
            }
            match unfiled_open {
                true if watched.unfiled.is_none() => {
                    watched.unfiled = Some(Listing::watch(&building, BlockQuery::Unfiled));
                }
                true => {}
                false => watched.unfiled = None,
            }
            watched.system = system.iter().flatten().map(|block| block.id).collect();
            watched.workspaces = sections.iter().map(|block| block.id).collect();
            let shown: HashSet<Uuid> = sections
                .iter()
                .map(|block| block.id)
                .filter(|id| !collapsed.contains(id))
                .collect();
            watched.sections.retain(|id, _| shown.contains(id));
            for id in &shown {
                watched
                    .sections
                    .entry(*id)
                    .or_insert_with(|| Listing::watch(&building, BlockQuery::References(*id)));
            }
            shapes.pins.retain(|section, _| shown.contains(section));
            let pinned: HashMap<Uuid, Vec<Uuid>> = shown
                .iter()
                .map(|section| (*section, shapes.pinned(*section)))
                .collect();
            let mut builder = Builder {
                account: host.account_id(),
                client: &building,
                types: types.as_ref(),
                watched: &mut watched,
                clock,
                rows: Vec::new(),
                pinned,
                seen: HashSet::new(),
                used: HashSet::new(),
                entered: entered.get(),
                arranged,
                shapes: &mut shapes,
                labels: HashMap::new(),
                labelled: 0,
            };
            match listed {
                Ok(_) if sections.is_empty() => {
                    builder
                        .rows
                        .push(Row::note(Vec::new(), 0, "No workspaces yet"))
                }
                Err(Some(error)) => builder.rows.push(Row::note(Vec::new(), 0, &error)),
                Ok(_) | Err(None) => {}
            }
            let my_files =
                be_sdk_beui::be_block::my_files(host.organization_id(), host.account_id());
            let unfiled_after = sections
                .iter()
                .find(|section| section.id == my_files)
                .or(sections.last())
                .map(|section| section.id);
            if roots_listed && unfiled_after.is_none() {
                builder.push_unfiled(unfiled_open);
            }
            for section in sections {
                let open = shown.contains(&section.id);
                let id = section.id;
                builder.push_section(section, open);
                if Some(id) == unfiled_after {
                    builder.push_unfiled(unfiled_open);
                }
            }
            builder.push_offers(offered);
            // A local account has no server, so nothing is ever shared with it.
            if host.offers_share() {
                builder.push_shared(loose, !shared_closed);
            }
            builder.push_orphans(showing);
            builder.push_system(system, system_open);
            let (built, due) = builder.finish();
            drop(watched);
            shapes.finish(&built);
            drop(shapes);
            if let Some(due) = due {
                timer.start(due.saturating_duration_since(clock.now));
            }
            keyed.reconcile(built.iter().map(|row| (row.key.clone(), row)));
            outline.set(built.iter().map(Outlined::of).collect());
        });

        // The rows in order, each as its own signal holds it: a reader of every row runs again
        // for any row's change, as one of the order does.
        let rows = create_memo(move || {
            let rows: Vec<ReadSignal<Row>> = keyed
                .keys()
                .with(|keys| keys.iter().filter_map(|key| keyed.try_get(key)).collect());
            rows.into_iter().map(|row| row.get()).collect::<Vec<_>>()
        });
        Self {
            inner: store(Inner { watched }),
            keyed,
            rows,
            outline,
            folded,
            expanded,
            collapsed,
            remembered,
            entered,
        }
    }

    pub(crate) fn entered(&self) -> Signal<Option<RowKey>> {
        self.entered
    }

    /// Every row, in order. Its readers run for any row's change: one that needs only the rows'
    /// places reads `outline`, and one row `row` or `find`.
    pub(crate) fn rows(&self) -> Memo<Vec<Row>> {
        self.rows
    }

    /// Where each row is, in order, which changes only when the build places the rows anew, not
    /// for a row's own change (a rename).
    pub(crate) fn outline(&self) -> ReadSignal<Vec<Outlined>> {
        self.outline.read_only()
    }

    pub(crate) fn row(&self, key: RowKey) -> Memo<Option<Row>> {
        let tree = *self;
        create_memo(move || tree.find(&key))
    }

    /// Row `key`, read where it tracks: a reader runs again when that row changes, and when the
    /// rows' keys do (one comes or goes), not for another row's change.
    pub(crate) fn find(&self, key: &RowKey) -> Option<Row> {
        self.keyed.keys().with(|_| ());
        self.keyed.try_get(key).map(|row| row.get())
    }

    pub(crate) fn remember(&self, id: Uuid, block_type: Uuid) {
        self.inner.with(|inner| {
            inner
                .watched
                .borrow_mut()
                .block_types
                .insert(id, block_type)
        });
        self.remembered.notify();
    }

    pub(crate) fn workspaces(&self) -> HashSet<Uuid> {
        self.inner
            .with(|inner| inner.watched.borrow().workspaces.clone())
    }

    pub(crate) fn toggle(&self, key: &RowKey, id: Option<Uuid>, expanded: bool) {
        match key {
            RowKey::Orphans => {
                let folded = self.folded.get_untracked();
                self.folded.set(Folded {
                    orphans_open: !folded.orphans_open,
                    ..folded
                });
            }
            RowKey::Shared => {
                let folded = self.folded.get_untracked();
                self.folded.set(Folded {
                    shared_closed: !folded.shared_closed,
                    ..folded
                });
            }
            RowKey::System => {
                let folded = self.folded.get_untracked();
                self.folded.set(Folded {
                    system_open: !folded.system_open,
                    ..folded
                });
            }
            RowKey::Unfiled => {
                let folded = self.folded.get_untracked();
                self.folded.set(Folded {
                    unfiled_open: !folded.unfiled_open,
                    ..folded
                });
            }
            RowKey::Block(path)
                if path.len() == 1 && id.is_some_and(|id| self.workspaces().contains(&id)) =>
            {
                let Some(id) = id else {
                    return;
                };
                self.collapsed.update(|collapsed| match expanded {
                    true => {
                        collapsed.insert(id);
                    }
                    false => {
                        collapsed.remove(&id);
                    }
                });
            }
            RowKey::Block(_) => {
                let Some(id) = id else {
                    return;
                };
                self.expanded.update(|open| match expanded {
                    true => {
                        open.remove(&id);
                    }
                    false => {
                        open.insert(id);
                    }
                });
            }
            RowKey::Offered
            | RowKey::Offer(_)
            | RowKey::Note(_)
            | RowKey::SharedNote
            | RowKey::OrphansNote
            | RowKey::SystemNote
            | RowKey::UnfiledNote
            | RowKey::Pinned(_) => {}
        }
    }

    pub(crate) fn expand(&self, ancestors: impl IntoIterator<Item = Uuid>) {
        let ancestors: Vec<_> = ancestors.into_iter().collect();
        self.expanded.update(|open| open.extend(ancestors));
    }

    pub(crate) fn show_orphans(&self) {
        let folded = self.folded.get_untracked();
        self.folded.set(Folded {
            orphans_open: true,
            ..folded
        });
    }

    pub(crate) fn show_unfiled(&self) {
        let folded = self.folded.get_untracked();
        self.folded.set(Folded {
            unfiled_open: true,
            ..folded
        });
    }

    pub(crate) fn reveal_system(&self, root: Option<Uuid>) {
        let held = self
            .inner
            .with(|inner| root.is_some_and(|id| inner.watched.borrow().system.contains(&id)));
        let folded = self.folded.get_untracked();
        if held && !folded.system_open {
            self.folded.set(Folded {
                system_open: true,
                ..folded
            });
        }
    }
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

struct Builder<'a> {
    account: Uuid,
    client: &'a Blocks,
    types: &'a dyn BlockTypes,
    watched: &'a mut Watched,
    clock: Clock,
    rows: Vec<Row>,
    pinned: HashMap<Uuid, Vec<Uuid>>,
    seen: HashSet<Uuid>,
    used: HashSet<Uuid>,
    entered: Option<RowKey>,
    /// Each container listed sorted, and its sort: it takes no reordering.
    arranged: HashMap<Uuid, Sort>,
    shapes: &'a mut Shapes,
    /// The label of the first row pushed for each block, as far as `rows` was read
    /// (`labelled`): what a row's inspection names its parent by.
    labels: HashMap<Uuid, String>,
    labelled: usize,
}

fn note_for(
    rows: &mut Vec<Row>,
    listed: Result<Vec<BlockInfo>, Option<String>>,
    empty: &str,
    note: impl Fn(&str) -> Row,
) -> Option<Vec<BlockInfo>> {
    match listed {
        Ok(blocks) if blocks.is_empty() => rows.push(note(empty)),
        Ok(blocks) => return Some(blocks),
        Err(Some(error)) => rows.push(note(&error)),
        Err(None) => {}
    }
    None
}

impl Builder<'_> {
    /// The rows built, and when they must be built again: what was watched for rows no longer
    /// shown is let go.
    fn finish(self) -> (Vec<Row>, Option<Instant>) {
        let Self {
            watched,
            rows,
            seen,
            used,
            clock,
            ..
        } = self;
        watched.shown.retain(|id, _| seen.contains(id));
        watched.used_by.retain(|id, _| used.contains(id));
        (rows, clock.due)
    }

    fn push_orphans(&mut self, open: bool) {
        self.rows.push(Row {
            key: RowKey::Orphans,
            label: "Recently Deleted".to_owned(),
            glyph: Some(ICON_ROTATE_CCW_CLOCK),
            section: true,
            expandable: true,
            expanded: open,
            ..Row::note(Vec::new(), 0, "Recently Deleted")
        });
        if !open {
            return;
        }
        let Some(orphans) = self.watched.orphans.as_ref() else {
            return;
        };
        let listed = self.clock.children(orphans, self.shapes, Reads::Shape);
        let Some(listed) = note_for(
            &mut self.rows,
            listed,
            "No recently deleted blocks",
            |label| Row::note_at(RowKey::OrphansNote, 1, label),
        ) else {
            return;
        };
        for block in listed {
            self.push(block, 1, true);
        }
    }

    /// The account's Unfiled: a flat list of what it holds, newest first (block ids are
    /// UUIDv7, so they sort by when they were made), each saying which app made it and where
    /// it is used.
    fn push_unfiled(&mut self, open: bool) {
        self.rows.push(Row {
            section: true,
            expandable: true,
            expanded: open,
            glyph: Some(ICON_INBOX),
            ..Row::note_at(RowKey::Unfiled, 0, "Unfiled")
        });
        if !open {
            return;
        }
        let Some(listing) = self.watched.unfiled.as_ref() else {
            return;
        };
        let listed = self.clock.children(listing, self.shapes, Reads::Shape);
        let Some(mut blocks) = note_for(&mut self.rows, listed, "Nothing unfiled", |label| {
            Row::note_at(RowKey::UnfiledNote, 1, label)
        }) else {
            return;
        };
        blocks.sort_by_key(|block| std::cmp::Reverse(block.id));
        for block in blocks {
            let used = self.used_in(block.id);
            let made_by = block.metadata.get(&CREATED_BY);
            let at = self.rows.len();
            self.push(block, 1, false);
            let row = &mut self.rows[at];
            row.unused = used.as_ref().is_some_and(Vec::is_empty);
            row.detail = Some(unfiled_detail(made_by, used));
        }
    }

    /// The names of the blocks that reference `id`, None while they load.
    fn used_in(&mut self, id: Uuid) -> Option<Vec<String>> {
        self.used.insert(id);
        let client = self.client;
        let listing = self
            .watched
            .used_by
            .entry(id)
            .or_insert_with(|| Listing::watch(client, BlockQuery::Backrefs(id)));
        let users = self
            .clock
            .children(listing, self.shapes, Reads::Named)
            .ok()?;
        Some(
            users
                .iter()
                .filter(|user| !user.deleted && user.id != id && places(user))
                .map(|user| user.label(self.types).name)
                .collect(),
        )
    }

    fn push_system(&mut self, blocks: Result<Vec<BlockInfo>, Option<String>>, open: bool) {
        self.rows.push(Row {
            section: true,
            expandable: true,
            expanded: open,
            glyph: Some(ICON_DATABASE),
            ..Row::note_at(RowKey::System, 0, "System")
        });
        if !open {
            return;
        }
        let Some(blocks) = note_for(&mut self.rows, blocks, "Nothing here yet", |label| {
            Row::note_at(RowKey::SystemNote, 1, label)
        }) else {
            return;
        };
        for block in blocks {
            self.push(block, 1, false);
        }
    }

    fn push_section(&mut self, section: BlockInfo, open: bool) {
        self.watched
            .block_types
            .insert(section.id, section.block_type);
        let path = vec![section.id];
        let mut row = describe(
            self.client,
            self.types,
            &self.watched.block_types,
            &section,
            Placement {
                key: RowKey::Block(path.clone()),
                depth: 0,
                container: None,
                expanded: false,
                trashed: false,
            },
            |id| id.to_string(),
        );
        row.section = true;
        if row.glyph.is_none() {
            row.glyph = Some(ICON_BOXES);
        }
        row.expandable = true;
        row.expanded = open;
        row.can_leave = section.author != Some(self.account);
        self.sorted_container(&mut row);
        self.rows.push(row);
        if !open {
            return;
        }
        let Some(watched) = self.watched.sections.get(&section.id) else {
            return;
        };
        let reads = Reads::sorted(self.arranged.get(&section.id));
        let listed = listed(self.clock.children(watched, self.shapes, reads));
        let listed = self.sort(section.id, listed);
        if matches!(&listed, Listed::Blocks(children) if !children.is_empty()) {
            self.push_pinned(section.id);
        }
        self.push_tree(Some(&path), |tree, rows| {
            tree.walk_listed(listed, &path, 1, false, rows);
        });
    }

    fn shown_block(&mut self, id: Uuid) -> Option<BlockInfo> {
        self.seen.insert(id);
        let client = self.client;
        let listing = self
            .watched
            .shown
            .entry(id)
            .or_insert_with(|| Listing::watch(client, BlockQuery::Block(id)));
        self.clock
            .children(listing, self.shapes, Reads::Named)
            .ok()?
            .into_iter()
            .next()
    }

    fn push_pinned(&mut self, section: Uuid) {
        let pinned = self.pinned.get(&section).cloned().unwrap_or_default();
        if pinned.is_empty() {
            return;
        }
        self.rows.push(Row {
            glyph: Some(ICON_PIN),
            ..Row::note_at(RowKey::Pinned(vec![section]), 1, "Pinned")
        });
        for id in pinned {
            let Some(info) = self.shown_block(id).filter(|info| !info.deleted) else {
                continue;
            };
            let mut row = describe(
                self.client,
                self.types,
                &self.watched.block_types,
                &info,
                Placement {
                    key: RowKey::Pinned(vec![section, id]),
                    depth: 2,
                    container: None,
                    expanded: false,
                    trashed: false,
                },
                |id| id.to_string(),
            );
            row.expandable = false;
            row.can_delete = false;
            row.tags = self.tags_of(&info);
            let entered = self.entered.as_ref() == Some(&row.key);
            self.rows.push(row);
            let listing = self.watched.expanded.get(&id);
            if let Some(listing) = listing.filter(|_| entered) {
                let reads = Reads::sorted(self.arranged.get(&id));
                let listed = listed(self.clock.children(listing, self.shapes, reads));
                let listed = sort_listed(&self.arranged, self.types, id, listed);
                self.push_tree(Some(&[id]), |tree, rows| {
                    tree.walk_listed(listed, &[id], 3, false, rows);
                });
            }
        }
    }

    fn tags_of(&mut self, info: &BlockInfo) -> Vec<ShownTag> {
        tags_of(&info.metadata)
            .into_iter()
            .filter_map(|tag| self.shown_block(tag).map(|tag| ShownTag::of(&tag)))
            .collect()
    }

    /// "Offered to you", while any block is: each offered block, which opens its share dialog,
    /// where its offer is accepted. It stays until accepted or withdrawn.
    fn push_offers(&mut self, offered: Vec<BlockInfo>) {
        if offered.is_empty() {
            return;
        }
        self.rows.push(Row {
            section: true,
            expanded: true,
            glyph: Some(ICON_CROWN),
            ..Row::note_at(RowKey::Offered, 0, "Offered to you")
        });
        for block in offered {
            self.watched.block_types.insert(block.id, block.block_type);
            let mut row = describe(
                self.client,
                self.types,
                &self.watched.block_types,
                &block,
                Placement {
                    key: RowKey::Offer(block.id),
                    depth: 1,
                    container: None,
                    expanded: false,
                    trashed: false,
                },
                |id| id.to_string(),
            );
            row.expandable = false;
            row.can_delete = false;
            row.can_reorder = false;
            self.rows.push(row);
        }
    }

    fn push_shared(&mut self, shared: Result<Vec<BlockInfo>, Option<String>>, open: bool) {
        self.rows.push(Row {
            key: RowKey::Shared,
            section: true,
            expandable: true,
            expanded: open,
            glyph: Some(ICON_USERS),
            ..Row::note_at(RowKey::Shared, 0, "Shared with me")
        });
        if !open {
            return;
        }
        let Some(shared) = note_for(
            &mut self.rows,
            shared,
            "Nothing has been shared with you",
            |label| Row::note_at(RowKey::SharedNote, 1, label),
        ) else {
            return;
        };
        for block in shared {
            let at = self.rows.len();
            let leavable = block.author != Some(self.account);
            self.push(block, 1, false);
            self.rows[at].can_leave = leavable;
        }
    }

    /// Pushes a block listed at the top of a section (no container) at `depth`, and what is
    /// open below it.
    fn push(&mut self, block: BlockInfo, depth: usize, trashed: bool) {
        self.push_tree(None, |tree, rows| {
            tree.walk(vec![block], &[], depth, trashed, rows);
        });
    }

    /// Pushes the rows `walk` walks: each block open below it (`Watched::expanded`, or the row
    /// entered) unfolds. What is empty says so as a folder entered does, as does `entered`, the
    /// folder the walk starts in, if it is one.
    fn push_tree(
        &mut self,
        entered: Option<&[Uuid]>,
        walk: impl FnOnce(&mut BlockTree, &mut Vec<TreeEntry>),
    ) {
        let inside = entered.map(<[Uuid]>::to_vec);
        let entered = self.entered.clone();
        let expanded = &self.watched.expanded;
        let clock = &mut self.clock;
        let shapes = &mut *self.shapes;
        let (arranged, types) = (&self.arranged, self.types);
        let mut entries = Vec::new();
        walk(
            &mut BlockTree {
                children: &mut |row| {
                    expanded
                        .get(&row.block.id)
                        .filter(|_| row.expanded)
                        .map(|listing| {
                            let reads = Reads::sorted(arranged.get(&row.block.id));
                            let listed = listed(clock.children(listing, shapes, reads));
                            sort_listed(arranged, types, row.block.id, listed)
                        })
                },
                open: &|row: &TreeBlock| {
                    let unfolds = expanded.contains_key(&row.block.id)
                        && !is_reference(row)
                        && !row.block.references.is_empty();
                    unfolds || entered.as_ref() == Some(&RowKey::Block(row.path.clone()))
                },
                shown: &|_| true,
                matches: None,
            },
            &mut entries,
        );
        for entry in entries {
            match entry {
                TreeEntry::Block(tree) => self.push_block(tree),
                TreeEntry::Note { path, depth, note } => {
                    let label = match note {
                        TreeNote::Failed(why) => why,
                        TreeNote::Empty
                            if inside.as_ref() == Some(&path)
                                || self.entered.as_ref() == Some(&RowKey::Block(path.clone())) =>
                        {
                            "Nothing here yet".to_owned()
                        }
                        TreeNote::Empty => "No references".to_owned(),
                    };
                    self.rows.push(Row::note(path, depth, &label));
                }
            }
        }
    }

    fn push_block(&mut self, tree: TreeBlock) {
        let TreeBlock {
            path,
            block,
            depth,
            container,
            in_deleted,
            ..
        } = tree;
        self.watched.block_types.insert(block.id, block.block_type);
        let expanded = self.watched.expanded.contains_key(&block.id);
        for row in &self.rows[self.labelled..] {
            if let Some(id) = row.id {
                self.labels.entry(id).or_insert_with(|| row.label.clone());
            }
        }
        self.labelled = self.rows.len();
        let labels = &self.labels;
        let mut row = describe(
            self.client,
            self.types,
            &self.watched.block_types,
            &block,
            Placement {
                key: RowKey::Block(path),
                depth,
                container,
                expanded,
                trashed: in_deleted,
            },
            |id| {
                labels
                    .get(&id)
                    .map_or_else(|| id.to_string(), |label| format!("{label} ({id})"))
            },
        );
        row.tags = self.tags_of(&block);
        self.sorted_container(&mut row);
        self.rows.push(row);
    }

    fn sort_of(&self, id: Uuid) -> Sort {
        self.arranged.get(&id).copied().unwrap_or_default()
    }

    fn sort(&self, id: Uuid, listed: Listed) -> Listed {
        sort_listed(&self.arranged, self.types, id, listed)
    }

    /// A container listed sorted keeps its own order: nothing is dropped among its children.
    fn sorted_container(&self, row: &mut Row) {
        let sort = row.id.map_or(Sort::BlockOrder, |id| self.sort_of(id));
        if sort != Sort::BlockOrder {
            row.orders_children = false;
            row.sorted = Some(sort);
        }
    }
}

/// `listed`, the children of container `id`, in the order its arrangement sorts them.
fn sort_listed(
    arranged: &HashMap<Uuid, Sort>,
    types: &dyn BlockTypes,
    id: Uuid,
    listed: Listed,
) -> Listed {
    match (listed, arranged.get(&id)) {
        (Listed::Blocks(mut blocks), Some(sort)) => {
            sort.apply(&mut blocks, types);
            Listed::Blocks(blocks)
        }
        (listed, _) => listed,
    }
}

/// A listing as the tree walks it: one still loading within its grace shows nothing yet.
fn listed(listed: Result<Vec<BlockInfo>, Option<String>>) -> Listed {
    match listed {
        Ok(blocks) => Listed::Blocks(blocks),
        Err(Some(why)) => Listed::Failed(why),
        Err(None) => Listed::Waiting,
    }
}

/// Whether a row is a link to a block that lives elsewhere, which does not unfold.
fn is_reference(row: &TreeBlock) -> bool {
    row.container
        .is_some_and(|id| row.block.parent != Some(BlockParent::Block(id)))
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

pub(crate) struct Placement {
    pub(crate) key: RowKey,
    pub(crate) depth: usize,
    pub(crate) container: Option<Uuid>,
    pub(crate) expanded: bool,
    pub(crate) trashed: bool,
}

#[cfg(test)]
thread_local! {
    /// How many rows were derived (`describe`, `patch`), which a test counts for a rename.
    pub(crate) static DERIVED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn derived() {
    #[cfg(test)]
    DERIVED.with(|derived| derived.set(derived.get() + 1));
}

pub(crate) fn describe(
    client: &Blocks,
    types: &dyn BlockTypes,
    block_types: &HashMap<Uuid, Uuid>,
    reference: &BlockInfo,
    placement: Placement,
    described: impl Fn(Uuid) -> String,
) -> Row {
    derived();
    // What it reads of the graph (its access, its container's) is the block's and its
    // container's shape, which the build watches (`Shapes`): read here, every row's info would
    // run the build again for any rename.
    untrack(|| describe_row(client, types, block_types, reference, placement, described))
}

fn describe_row(
    client: &Blocks,
    types: &dyn BlockTypes,
    block_types: &HashMap<Uuid, Uuid>,
    reference: &BlockInfo,
    placement: Placement,
    described: impl Fn(Uuid) -> String,
) -> Row {
    let Placement {
        key,
        depth,
        container,
        expanded,
        trashed,
    } = placement;
    let is_reference = container.is_some_and(|id| reference.parent != Some(BlockParent::Block(id)));
    let source = container.map_or_else(
        || match reference.parent {
            Some(BlockParent::Detached) => BlockParent::Detached,
            Some(BlockParent::Unfiled) => BlockParent::Unfiled,
            Some(BlockParent::Root | BlockParent::Block(_)) | None => BlockParent::Root,
        },
        BlockParent::Block,
    );
    let access = client.access(reference.id);
    let can_edit = access.can_edit();
    let can_add = types.child_operations(reference.block_type).add && can_edit;
    let can_delete = source != BlockParent::Detached
        && can_move_out_of(
            client,
            types,
            |id| block_types.get(&id).copied(),
            source,
            reference.id,
            is_reference,
        );
    let unlink = unlink_permission(client, types, block_types, container);
    let can_reorder = !trashed && can_reorder_in(client, types, block_types, container);
    let orders_children =
        !trashed && can_reorder_in(client, types, block_types, Some(reference.id));
    let expandable = !is_reference && !reference.references.is_empty();
    let label = reference
        .label(types)
        .deleted(reference.deleted && !trashed);
    let ordinary = label.reach == be_sdk_beui::be_sdk_ui::Reach::Open && !label.deleted;
    let default_glyph = label_glyph(&label);
    let (glyph, icon_color) = if ordinary {
        (
            reference
                .metadata
                .icon()
                .and_then(|icon| named(&icon))
                .or(default_glyph),
            reference
                .metadata
                .get(&ICON_COLOR)
                .or_else(|| types.color(reference.block_type)),
        )
    } else {
        (default_glyph, None)
    };
    let inspection = inspect(
        types,
        reference,
        &label.name,
        access,
        is_reference,
        described,
    );
    Row {
        key,
        id: Some(reference.id),
        block_type: reference.block_type,
        label: label.name.clone(),
        file_name: reference.file_name(),
        glyph,
        icon_color,
        thumbhash: reference
            .thumbhash()
            .filter(|_| ordinary)
            .map(|thumbhash| Thumbhash {
                hash: thumbhash.hash,
                width: thumbhash.width,
                height: thumbhash.height,
            }),
        automatic: label.automatic,
        depth,
        section: false,
        expandable,
        expanded: expandable && expanded,
        press: types.press(reference.block_type),
        container,
        source,
        is_reference,
        access,
        dynamic_artifact: reference.is_artifact(),
        parent: reference.parent,
        can_add,
        can_edit,
        can_delete,
        can_reorder,
        orders_children,
        can_leave: false,
        unlink,
        inspection: Some(inspection),
        deleted: reference.deleted,
        marked_deleted: label.deleted,
        sets_access: ordinary && reference.sets_access,
        settings: reference
            .metadata
            .get(&SETTINGS)
            .map(|settings| settings.0)
            .filter(|_| ordinary && access.can_view()),
        tags: Vec::new(),
        detail: None,
        unused: false,
        unread: match ordinary {
            true => reference.unread,
            false => 0,
        },
        sorted: None,
    }
}

fn inspect(
    types: &dyn BlockTypes,
    block: &BlockInfo,
    name: &str,
    access: AccessLevel,
    is_reference: bool,
    described: impl Fn(Uuid) -> String,
) -> Inspection {
    let parent = match block.parent {
        Some(BlockParent::Root) => "Root".to_owned(),
        Some(BlockParent::Detached) => "Recently Deleted".to_owned(),
        Some(BlockParent::Unfiled) => "Unfiled".to_owned(),
        Some(BlockParent::Block(id)) if block.deleted => {
            format!("{}, in Recently Deleted", described(id))
        }
        Some(BlockParent::Block(id)) => described(id),
        None => "Unknown".to_owned(),
    };
    let author = match block.author.filter(|author| !author.is_nil()) {
        Some(author) => author.to_string(),
        None => "Unknown".to_owned(),
    };
    let generated = block.artifact().map_or_else(
        || "No".to_owned(),
        |artifact| format!("From {}", type_name(types, artifact.source_type)),
    );
    Inspection {
        name: inspected_name(block, name),
        id: block.id.to_string(),
        block_type: type_name(types, block.block_type),
        author,
        parent,
        references: block.references.len().to_string(),
        access: access_name(access).to_owned(),
        generated,
        shown_as: match is_reference {
            true => "A link to a block that lives elsewhere".to_owned(),
            false => "The block itself".to_owned(),
        },
        size: inspected_size(block),
        tree_size: inspected_tree_size(block),
    }
}

/// What inspecting `block` says its name is, `name` being what its label shows.
fn inspected_name(block: &BlockInfo, name: &str) -> String {
    match block.named_by_hand() {
        true => name.to_owned(),
        false => format!("{name} (automatic)"),
    }
}

fn inspected_size(block: &BlockInfo) -> String {
    match block.tree_size == block.size {
        true => bytes_label(block.size),
        false => format!(
            "{} with what is inside, {} itself",
            bytes_label(block.tree_size),
            bytes_label(block.size)
        ),
    }
}

fn inspected_tree_size(block: &BlockInfo) -> String {
    match block.tree_size {
        0 => String::new(),
        bytes => bytes_label(bytes),
    }
}

fn type_name(types: &dyn BlockTypes, block_type: Uuid) -> String {
    match types.display_name(block_type) {
        Some(name) => format!("{name} ({block_type})"),
        None => block_type.to_string(),
    }
}

pub(crate) fn can_reorder_in(
    client: &Blocks,
    types: &dyn BlockTypes,
    block_types: &HashMap<Uuid, Uuid>,
    container: Option<Uuid>,
) -> bool {
    container.is_some_and(|id| {
        block_types
            .get(&id)
            .is_some_and(|block_type| types.child_operations(*block_type).reorder)
            && client.access(id).can_edit()
    })
}

pub(crate) fn unlink_permission(
    client: &Blocks,
    types: &dyn BlockTypes,
    block_types: &HashMap<Uuid, Uuid>,
    container: Option<Uuid>,
) -> Result<(), &'static str> {
    let held: Ready<(Uuid, Uuid)> = container
        .and_then(|id| Some((id, *block_types.get(&id)?)))
        .ok_or(Pending::Loading);
    match held {
        Ok((_, block_type)) if !types.child_operations(block_type).replace => {
            Err("This container doesn't support replacing a reference")
        }
        Ok((container, _)) if !client.access(container).can_edit() => {
            Err("You don't have permission to edit this container")
        }
        Ok(_) => Ok(()),
        Err(_) => Err("Loading…"),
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
