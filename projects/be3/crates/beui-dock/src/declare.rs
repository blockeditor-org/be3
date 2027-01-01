use be_lib_stable_hash::HashSet;
use beui_view::types::icons::Glyph;
use std::any::Any;
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use beui_dock_state::{
    DockAlign, DockBarPlacement, DockEdge, DockOpensIn, DockWindowOpening, SIDEBAR_WIDTH,
    SplitSize, TabId,
};
use beui_view::reactive::macro_support::OptionalTakes;
use beui_view::reactive::*;
use beui_view::types::{Direction, Image, Vec2};

use crate::link::DockPathPlace;

#[derive(Clone)]
pub(crate) struct DialogParts {
    /// What declares it: gone, so is the dialog, though a memo it was passed may not be.
    pub(crate) declared: ScopeContext,
    pub(crate) title: Memo<String>,
    pub(crate) notice: Memo<Option<String>>,
    pub(crate) icon: Memo<Option<Glyph>>,
    pub(crate) size: Memo<Vec2>,
    pub(crate) modal: Memo<bool>,
    pub(crate) on_close: Option<Callback<()>>,
    pub(crate) content: BuildFn<NodeId>,
}

impl DialogParts {
    pub(crate) fn alive(&self) -> bool {
        self.declared.is_alive()
    }
}

/// A tab's key. `key()` names it as a stable string: saved layouts and a dock declared to a host
/// across apps use it, so it must not change between runs.
pub trait DockKey: Clone + Eq + Hash + 'static {
    fn key(&self) -> String;
}

impl DockKey for TabId {
    fn key(&self) -> String {
        self.value().to_string()
    }
}

impl DockKey for u64 {
    fn key(&self) -> String {
        self.to_string()
    }
}

impl DockKey for String {
    fn key(&self) -> String {
        self.clone()
    }
}

impl DockKey for &'static str {
    fn key(&self) -> String {
        (*self).to_owned()
    }
}

/// A tab's id as the declarations hold it: a caller's `DockKey`, or one the dock derived for a tab
/// declared without one. Any `DockKey` passes as one, so the declarations need no key type and a
/// dock whose tabs are all derived names none.
#[derive(Clone)]
pub struct DockId {
    key: String,
    value: Option<Rc<dyn Any>>,
}

impl DockId {
    pub fn of<K: DockKey>(key: &K) -> Self {
        Self {
            key: key.key(),
            value: Some(Rc::new(key.clone())),
        }
    }

    pub(crate) fn derived(key: String) -> Self {
        Self { key, value: None }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub(crate) fn is_derived(&self) -> bool {
        self.value.is_none()
    }

    pub(crate) fn value(&self) -> Option<&dyn Any> {
        self.value.as_deref()
    }

    /// The caller's key, for a tab that has one. A dock read through a `DockingLayout<K>` keys
    /// every tab it gives an id with a `K`.
    pub(crate) fn as_key<K: DockKey>(&self) -> Option<K> {
        let key = self.value()?.downcast_ref::<K>().cloned();
        debug_assert!(
            key.is_some(),
            "the tab {:?} is keyed by another type than its layout's ({})",
            self.key,
            std::any::type_name::<K>()
        );
        key
    }
}

impl PartialEq for DockId {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.is_derived() == other.is_derived()
    }
}

impl Eq for DockId {}

impl Hash for DockId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.key.hash(state);
        self.is_derived().hash(state);
    }
}

impl std::fmt::Debug for DockId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DockId({:?})", self.key)
    }
}

pub struct ByDockKey;

impl<K: DockKey> OptionalTakes<K, ByDockKey> for DockId {
    fn take_some(value: K) -> Self {
        DockId::of(&value)
    }
}

/// A key the caller gave, or the one derived the first time the dock read it: kept, so a node
/// keeps its key while it is declared whatever its siblings do.
pub(crate) struct Keyed<T> {
    given: Option<T>,
    derived: RefCell<Option<T>>,
}

impl<T: Clone + Eq + Hash> Keyed<T> {
    fn new(given: Option<T>) -> Self {
        Self {
            given,
            derived: RefCell::new(None),
        }
    }

    /// The key, once the dock has read it.
    pub(crate) fn keyed(&self) -> T {
        self.known().expect("the dock keys a node when it reads it")
    }

    /// The key given or kept, before this read.
    pub(crate) fn known(&self) -> Option<T> {
        self.given.clone().or_else(|| self.derived.borrow().clone())
    }

    /// The key given or kept, else `derive`'s, stepped past every key `held` already (with
    /// `step(base, n)`), and held from then on. `held` starts with every key given or kept, so
    /// a node declared before one that already has a key never takes it.
    pub(crate) fn get(
        &self,
        held: &mut HashSet<T>,
        derive: impl FnOnce() -> T,
        step: impl Fn(&T, usize) -> T,
    ) -> T {
        if let Some(known) = self.known() {
            held.insert(known.clone());
            return known;
        }
        let base = derive();
        let mut key = base.clone();
        let mut next = 1;
        while held.contains(&key) {
            key = step(&base, next);
            next += 1;
        }
        held.insert(key.clone());
        *self.derived.borrow_mut() = Some(key.clone());
        key
    }
}

pub struct DockNode {
    pub(crate) kind: NodeKind,
}

pub(crate) enum NodeKind {
    Split {
        key: Keyed<String>,
        direction: Direction,
        size: Option<Memo<SplitSize>>,
        children: Run<DockNode>,
    },
    Pane {
        key: Keyed<String>,
        active: Option<DockId>,
        vertical: bool,
        icons_only: bool,
        sidebar: f32,
        locked: bool,
        bare: bool,
        stage: bool,
        hide_empty_bar: bool,
        first_page_of: Option<DockId>,
        empty: Option<BuildFn<NodeId>>,
        entries: Run<DockEntry>,
    },
    Window {
        key: String,
        opens: DockWindowOpening,
        hidden: bool,
        children: Run<DockNode>,
    },
    Dialog {
        id: DockId,
        parent: Memo<DockId>,
        parts: DialogParts,
    },
    Bar {
        id: DockId,
        parent: Option<DockId>,
        placement: DockBarPlacement,
        display: Option<String>,
        like: Option<DockId>,
        title: Option<Memo<String>>,
        content: BuildFn<NodeId>,
    },
    Closed {
        id: DockId,
        closed: ClosedParts,
    },
    Lifted {
        id: DockId,
        lifted: u64,
        parts: ClosedParts,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct ClosedParts {
    pub(crate) title: Memo<String>,
    pub(crate) icon: Memo<Option<Glyph>>,
    pub(crate) on_open: Callback<()>,
}

pub struct DockEntry {
    pub(crate) kind: EntryKind,
}

pub(crate) enum EntryKind {
    Tab {
        /// What declares it: gone, so is the tab, though a memo it was passed may not be.
        declared: ScopeContext,
        id: Keyed<DockId>,
        title: Memo<String>,
        icon: Memo<Option<Glyph>>,
        picture: Memo<Option<Image>>,
        unread: Memo<u32>,
        on_close: Option<Callback<()>>,
        on_add: Option<Callback<()>>,
        may_rename: Memo<bool>,
        on_rename: Callback<String>,
        back_closes: Memo<bool>,
        opens_in: Option<DockOpensIn<DockId>>,
        path: Memo<Vec<DockPathPlace>>,
        on_path: Option<Callback<usize>>,
        may_fullscreen: Memo<bool>,
        may_hide: bool,
        see_through: bool,
        bare: bool,
        starts_shown: bool,
        group: Memo<Option<String>>,
        notice: Memo<Option<String>>,
        content: BuildFn<NodeId>,
    },
    Group {
        declared: ScopeContext,
        key: String,
        title: Option<Memo<String>>,
        pinned: bool,
        children: Run<DockNode>,
    },
}

beui_view::value_child_type!(DockNode);
beui_view::value_child_type!(DockEntry);

/// The scope of the component declaring part of a dock.
fn declaring() -> ScopeContext {
    current_scope().expect("a component runs in a scope")
}

/// Two children; `size` is the first one's share, followed until the user moves the splitter. Left
/// out, a split with the stage on one side gives the other side `SIDE_PANEL_WIDTH`, and any other
/// split halves. `id` is saved with the layout; left out, it is the split's place under its parent.
#[component]
pub fn DockSplit(
    id: Option<String>,
    #[prop(default = Direction::Horizontal)] direction: Direction,
    size: Option<Prop<SplitSize>>,
    children: Children<DockNode>,
) -> DockNode {
    DockNode {
        kind: NodeKind::Split {
            key: Keyed::new(id),
            direction,
            size: size.map(|size| size.memo()),
            children: children.into_run(),
        },
    }
}

/// `id` is saved with the layout so a saved layout finds this pane after the code changes; left
/// out, it is the pane's place under its parent (`stage` for the stage).
/// `bare` hides the tab bar: the pane holds one tab and takes no tab dropped onto it, only a split
/// at its edge (a joined dock's single pane uses it). A pane with an `empty` view is never closed:
/// emptied, it shows that view, under its bar's grip unless `hide_empty_bar` drops the bar while it
/// is empty. `locked` makes it an area that keeps its tabs (`DockState::home`); every pane of a dock
/// with a stage is locked.
///
/// `stage` marks an editor's stage: bare, holding one tab (untitled, as its dock names it after the
/// tab it joined), focused when the dock starts, and what the gathered mode keeps
/// (`DockState::stage_of`). One with `first_page_of` holds the first page of that tab, which stands
/// beside the other panes, with no bar: a dock with too little room lays it over them when asked, and
/// a stacked one shows it beneath that tab. A dock has one of them at most.
#[component]
pub fn DockPane(
    id: Option<String>,
    active: Option<DockId>,
    #[prop(default = false)] vertical: bool,
    #[prop(default = false)] icons_only: bool,
    #[prop(default = SIDEBAR_WIDTH)] sidebar_width: f32,
    #[prop(default = false)] locked: bool,
    #[prop(default = false)] bare: bool,
    #[prop(default = false)] stage: bool,
    #[prop(default = false)] hide_empty_bar: bool,
    first_page_of: Option<DockId>,
    empty: Option<BuildFn<NodeId>>,
    children: Children<DockEntry>,
) -> DockNode {
    DockNode {
        kind: NodeKind::Pane {
            key: Keyed::new(id),
            active,
            vertical,
            icons_only,
            sidebar: sidebar_width,
            locked,
            bare: bare || stage,
            stage,
            hide_empty_bar,
            first_page_of,
            empty,
            entries: children.into_run(),
        },
    }
}

/// A floating window holding `children`, which `opens` there the first time it is added. `hidden`
/// opens it hidden and unfocused then, as `DockState::hide_window` leaves a window: placed nowhere
/// until one of its tabs is shown; a window already there keeps whether it shows.
#[component]
pub fn DockWindow(
    id: String,
    opens: DockWindowOpening,
    #[prop(default = false)] hidden: bool,
    children: Children<DockNode>,
) -> DockNode {
    DockNode {
        kind: NodeKind::Window {
            key: id,
            opens,
            hidden,
            children: children.into_run(),
        },
    }
}

/// A dialog hung from the tab (or dialog) `parent`, shown exactly while that tab is shown. It is
/// not part of the `DockState`, is never dragged and never saved; a key declared both as a dialog
/// and as a tab is only a dialog. `modal` blocks only the parent's panel: a press there flashes the
/// innermost modal dialog, and the parent's tab label shows a waiting dot. While there is a
/// `notice`, its header shows that in place of the title.
#[component]
pub fn DockDialog<K>(
    id: K,
    parent: Prop<K>,
    title: Prop<String>,
    #[prop(default = None)] notice: Prop<Option<String>>,
    #[prop(default = None)] icon: Prop<Option<Glyph>>,
    size: Prop<Vec2>,
    #[prop(default = false)] modal: Prop<bool>,
    on_close: Option<Callback<()>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> DockNode
where
    K: DockKey,
{
    DockNode {
        kind: NodeKind::Dialog {
            id: DockId::of(&id),
            parent: create_memo(move || DockId::of(&parent.get())),
            parts: DialogParts {
                declared: declaring(),
                title: title.memo(),
                notice: notice.memo(),
                icon: icon.memo(),
                size: size.memo(),
                modal: modal.memo(),
                on_close,
                content,
            },
        },
    }
}

/// A tool bar its owner draws entirely, grip included. With a `parent` it shows only while that tab
/// is shown, wherever the tab goes; without one it belongs to the dock and wraps it. `placement` is
/// only where it starts: the user's placement is saved with the layout. A hidden bar keeps its body
/// built.
///
/// `title` names one that shows all the time its tab does: the frame's menu turns it on and off
/// (`Docking`), and so its grip's menu can hide it. One that shows only at times, as a selection's
/// does, has none, and can't be hidden.
///
/// One with no `parent` is on the first display the dock is on, or on `display`, by the name its
/// host knows that by, until it is moved to another. `like`, a bar of the first display, is the one
/// it is the counterpart of there, which it starts out placed as.
#[component]
pub fn DockBar<K>(
    id: K,
    parent: Option<K>,
    #[prop(default = DockBarPlacement::Over(DockEdge::Top, DockAlign::Center))]
    placement: DockBarPlacement,
    display: Option<String>,
    like: Option<K>,
    title: Option<Prop<String>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> DockNode
where
    K: DockKey,
{
    DockNode {
        kind: NodeKind::Bar {
            id: DockId::of(&id),
            parent: parent.as_ref().map(DockId::of),
            placement,
            display,
            like: like.as_ref().map(DockId::of),
            title: title.map(|title| title.memo()),
            content,
        },
    }
}

/// A tab closed before, which the switcher of a stacked dock lists after the open ones, in the order
/// these are declared; a wide dock shows none of them. `id` is that of no open tab, and `on_open`
/// asks the caller to declare its documents again (`DockingLayout::put_back` lays them as they were).
#[component]
pub fn DockClosedTab<K>(
    id: K,
    title: Prop<String>,
    #[prop(default = None)] icon: Prop<Option<Glyph>>,
    on_open: Callback<()>,
) -> DockNode
where
    K: DockKey,
{
    DockNode {
        kind: NodeKind::Closed {
            id: DockId::of(&id),
            closed: ClosedParts {
                title: title.memo(),
                icon: icon.memo(),
                on_open,
            },
        },
    }
}

/// The tab of what an editor drags out of itself, which it numbered `lifted`: `id` is that of an open
/// tab, or of the one it would open. Whoever shows the dock takes it among its tabs
/// (`DockHostLayout::carry_lifted`). Dropped, an open one moves there; for any other `on_open` asks the
/// caller to declare that tab, and in the same change this no more: it lands where it was dropped, or,
/// with no such tab, is let go of.
#[component]
pub fn DockLiftedTab<K>(
    id: K,
    lifted: u64,
    title: Prop<String>,
    #[prop(default = None)] icon: Prop<Option<Glyph>>,
    on_open: Callback<()>,
) -> DockNode
where
    K: DockKey,
{
    DockNode {
        kind: NodeKind::Lifted {
            id: DockId::of(&id),
            lifted,
            parts: ClosedParts {
                title: title.memo(),
                icon: icon.memo(),
                on_open,
            },
        },
    }
}

/// A tab is closed when it stops being declared, even for a moment (a `Show` that flips, a
/// `ForEach` rebuilt from new keys), losing its place, history and panel. `on_close` gives it a
/// close button and has the caller stop declaring it: back leaves a page over another out of sight
/// until then, however long it takes. A tab whose caller may refuse says `back_closes=false`, also only
/// once it was asked, and then stands beside. `on_add` has a stacked dock offer to add
/// another document beside it, in its switcher and to a swipe past the last, and asks the caller for
/// one. `on_rename` is told the name typed in the tab, where `may_rename`: a double click on it, or F2
/// while it has the focus, edits its title there.
///
/// `id` is any `DockKey`; left out, it is derived from the tab's title and its place among its
/// pane's tabs of that title. Give one to a tab the code shows, reads or saves by key.
///
/// In a dock with a stage, the body of a tab outside a bare pane is the standard panel: a
/// `Scroll` filling it and padding inside that, around the content. `bare` opts
/// out, for a body that fills the panel itself, as one that scrolls its own rows does.
///
/// There, one with a title and no `on_close` beside the stage is a pane the frame's menu turns on and
/// off (`Docking`), which also `DockingLayout::show` turns on. `starts_shown=false` is for one opened
/// when it is wanted: it starts turned off, and has a close button, which turns it off again.
///
/// `back_closes=false` keeps back from closing the tab as it leaves it (a program's window, whose
/// close ends the program, or asks first). `opens_in` names the open document whose tab this one is added to, after it, beside
/// it or over it, rather than as a tab of its own; it counts only as the tab is added.
/// `path` is the places above this one, from the outermost, which its tab, while it is
/// shown and there is room, and the switcher show before its name; left out, they are the pages it lies over. A pick of one tells `on_path` which, which may
/// be gone by then.
/// `see_through` shows what is drawn under the dock, so nothing fills behind it and it never floats
/// into a window. `group` names which tabs are one app's, for `next_of_group`.
/// `unread` shows beside the title as a badge (`CountBadge`, "3 unread" to a pointer or a screen
/// reader) when it is not zero: what is unread in a tab's block. `notice` shows in place of the title while there is one, such as how to come back from what the tab does with the
/// pointer. `may_fullscreen` adds Full screen / Leave full screen to the tab's menu; the dock binds
/// no key to leave it, so content that enters it some other way offers its own way out. `may_hide`
/// lets the person and the content hide its floating window: only for a shell that lists hidden
/// windows (the desktop's window bar), as nothing else in the dock but the switcher shows one again.
#[component]
pub fn DockTab(
    id: Option<DockId>,
    #[prop(default = String::new())] title: Prop<String>,
    #[prop(default = None)] icon: Prop<Option<Glyph>>,
    #[prop(default = None)] picture: Prop<Option<Image>>,
    #[prop(default = 0)] unread: Prop<u32>,
    on_close: Option<Callback<()>>,
    on_add: Option<Callback<()>>,
    #[prop(default = false)] may_rename: Prop<bool>,
    on_rename: Callback<String>,
    #[prop(default = true)] back_closes: Prop<bool>,
    opens_in: Option<DockOpensIn<DockId>>,
    #[prop(default = Vec::new())] path: Prop<Vec<DockPathPlace>>,
    on_path: Option<Callback<usize>>,
    #[prop(default = false)] may_fullscreen: Prop<bool>,
    #[prop(default = false)] may_hide: bool,
    #[prop(default = false)] see_through: bool,
    #[prop(default = false)] bare: bool,
    #[prop(default = true)] starts_shown: bool,
    #[prop(default = None)] group: Prop<Option<String>>,
    #[prop(default = None)] notice: Prop<Option<String>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> DockEntry {
    DockEntry {
        kind: EntryKind::Tab {
            declared: declaring(),
            id: Keyed::new(id),
            title: title.memo(),
            icon: icon.memo(),
            picture: picture.memo(),
            unread: unread.memo(),
            on_close,
            on_add,
            may_rename: may_rename.memo(),
            on_rename,
            back_closes: back_closes.memo(),
            opens_in,
            path: path.memo(),
            on_path,
            may_fullscreen: may_fullscreen.memo(),
            may_hide,
            see_through,
            bare,
            starts_shown,
            group: group.memo(),
            notice: notice.memo(),
            content,
        },
    }
}

#[component]
pub fn DockGroup(
    id: String,
    title: Option<Prop<String>>,
    #[prop(default = false)] pinned: bool,
    children: Children<DockNode>,
) -> DockEntry {
    DockEntry {
        kind: EntryKind::Group {
            declared: declaring(),
            key: id,
            title: title.map(|title| title.memo()),
            pinned,
            children: children.into_run(),
        },
    }
}
