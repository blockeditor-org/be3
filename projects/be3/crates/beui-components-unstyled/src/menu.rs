use crate::actions::{
    Action, MenuNode, action_checked, action_disabled, action_glyph, action_label,
};
use crate::anchored::popup_area;
use crate::back_slide::{BackSlideApi, PageMove};
use crate::layer_stack::{Overlay, steps_back};
use crate::sheet::sheet_pages;
use accesskit::{Node, Role};
use beui_view::reactive::NodeId;
use beui_view::types::Dismiss;
use beui_view::types::Extent;
use beui_view::types::Placement;
use beui_view::types::icons::Glyph;
use beui_view::types::{Key, KeyPress, PointerPress, Pos2, vec2};

use crate::roving::{CompositeEntry, CompositeEntryHandle, Roving, RovingFocus, RovingOptions};
use crate::typeahead::Typeahead;
use beui_view::measure::{measure, window_rect};
use beui_view::primitives::*;
use beui_view::reactive::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How long the pointer stays on a row before its submenu opens, or before
/// another row's open submenu gives way to the row it is on.
pub const SUBMENU_DELAY: Duration = Duration::from_millis(120);

/// How long the pointer may rest on another row while it heads for the open
/// submenu before that row takes over.
pub const SUBMENU_GRACE: Duration = Duration::from_millis(300);

/// How many tiles stand side by side in a menu's grid, which the arrow keys walk by.
pub const GRID_COLUMNS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuRowKind {
    Row,
    /// A row that only says something ([`MenuNote`]).
    Note,
    Caption,
    /// A grid of [`GRID_COLUMNS`] columns, whose face places a [`MenuTiles`] in its own grid.
    Grid,
    Tile,
    Back,
}

/// What a row shows before its label.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuMark {
    None,
    /// Nothing, in the room the marks of the rows around it take.
    Blank,
    /// The way back, on a page's back row.
    Back,
    Glyph(Glyph),
    /// The item's check or radio mark, in the place of the icon it has none of.
    Checked,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum MenuThen {
    #[default]
    Close,
    Back,
    Stay,
}

pub struct MenuRowHandle {
    pub kind: MenuRowKind,
    pub label: Prop<String>,
    pub lead: Prop<String>,
    pub glyph: Prop<Option<Glyph>>,
    pub glyph_color: Prop<Option<beui_view::types::Color>>,
    pub detail: Prop<String>,
    pub checked: Prop<Option<bool>>,
    pub radio: bool,
    pub mark: Memo<MenuMark>,
    /// Whether its check or radio mark is shown at its end, as its icon has the place before
    /// its label.
    pub end_mark: Memo<bool>,
    pub shortcut: Prop<String>,
    pub disabled: Prop<bool>,
    pub danger: Prop<bool>,
    pub separated: Prop<bool>,
    pub has_submenu: Prop<bool>,
    pub depth: Prop<Option<usize>>,
    pub expanded: Prop<Option<bool>>,
    pub toggle: Callback<()>,
    pub pointed: ReadSignal<bool>,
    /// Whether it is pressed, or its page slides over it.
    pub active: Prop<bool>,
    pub focused: ReadSignal<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Row,
    Note,
    Caption,
    Grid,
}

pub struct MenuItem {
    kind: Kind,
    pub(crate) label: Memo<String>,
    lead: Memo<String>,
    pub(crate) glyph: Memo<Option<Glyph>>,
    glyph_color: Memo<Option<beui_view::types::Color>>,
    detail: Memo<String>,
    checked: Memo<Option<bool>>,
    radio: bool,
    shortcut: Memo<String>,
    pub(crate) disabled: Memo<bool>,
    danger: Memo<bool>,
    separated: Memo<bool>,
    depth: Memo<Option<usize>>,
    expanded: Binding<Option<bool>>,
    page: bool,
    then: MenuThen,
    test_id: Option<Prop<String>>,
    pub(crate) action: Option<Action>,
    pub(crate) on_click: Callback<()>,
    pub(crate) children: Run<MenuItem>,
}

beui_view::value_child_type!(MenuItem);

impl TakesTestId for MenuItem {
    type Named = Self;

    fn take_test_id(mut self, test_id: Prop<String>) -> Self {
        self.test_id = Some(test_id);
        self
    }
}

impl MenuItem {
    fn is_row(&self) -> bool {
        matches!(self.kind, Kind::Row | Kind::Note)
    }

    fn opens(&self) -> bool {
        self.is_row() && !self.children.get_untracked().is_empty()
    }

    fn spoken(&self) -> Memo<String> {
        let (lead, label) = (self.lead, self.label);
        create_memo(move || {
            let lead = lead.get();
            match lead.is_empty() {
                true => label.get(),
                false => format!("{lead} {}", label.get()),
            }
        })
    }

    fn toggle(&self) {
        if let Some(expanded) = self.expanded.get_untracked() {
            self.expanded.set(Some(!expanded));
        }
    }
}

#[component]
pub fn MenuItem(
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] lead: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] glyph_color: Prop<Option<beui_view::types::Color>>,
    #[prop(default = String::new())] detail: Prop<String>,
    /// Whether a checkbox or radio item is checked; `None` for a plain item. `Some` or `None`
    /// for the item's life: its row's role is read once, when it is built.
    #[prop(default = None)]
    checked: Prop<Option<bool>>,
    #[prop(default = false)] radio: bool,
    #[prop(default = String::new())] shortcut: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] danger: Prop<bool>,
    #[prop(default = false)] separated: Prop<bool>,
    #[prop(default = None)] depth: Prop<Option<usize>>,
    expanded: Binding<Option<bool>>,
    #[prop(default = false)] page: bool,
    #[prop(default = MenuThen::Close)] then: MenuThen,
    action: Option<Action>,
    on_click: Callback<()>,
    children: Children<MenuItem>,
) -> MenuItem {
    let label = action_label(action.as_ref(), label);
    let glyph = action_glyph(action.as_ref(), glyph);
    let disabled = action_disabled(action.as_ref(), disabled);
    let checked = action_checked(action.as_ref(), checked);
    let radio = radio || action.as_ref().is_some_and(Action::is_radio);
    let shortcut = match (&shortcut, action.as_ref().and_then(Action::shortcut_label)) {
        (Prop::Static(set), Some(chord)) if set.is_empty() => Prop::Static(chord),
        _ => shortcut,
    };
    MenuItem {
        kind: Kind::Row,
        label: label.memo(),
        lead: lead.memo(),
        glyph: glyph.memo(),
        glyph_color: glyph_color.memo(),
        detail: detail.memo(),
        checked: checked.memo(),
        radio,
        shortcut: shortcut.memo(),
        disabled: disabled.memo(),
        danger: danger.memo(),
        separated: separated.memo(),
        depth: depth.memo(),
        expanded,
        page,
        then,
        test_id: None,
        action,
        on_click,
        children: children.into_run(),
    }
}

/// A row that says something and does nothing: what stands, or what to beware of. The keyboard
/// stops at it, so that a screen reader reads it too.
#[component]
pub fn MenuNote(
    label: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = String::new())] detail: Prop<String>,
) -> MenuItem {
    MenuItem {
        kind: Kind::Note,
        glyph: glyph.memo(),
        detail: detail.memo(),
        disabled: create_memo(|| true),
        ..plain(label, Run::default())
    }
}

#[component]
pub fn MenuCaption(label: Prop<String>) -> MenuItem {
    MenuItem {
        kind: Kind::Caption,
        ..plain(label, Run::default())
    }
}

#[component]
pub fn MenuGrid(children: Children<MenuItem>) -> MenuItem {
    MenuItem {
        kind: Kind::Grid,
        ..plain(Prop::Static(String::new()), children.into_run())
    }
}

fn plain(label: Prop<String>, children: Run<MenuItem>) -> MenuItem {
    MenuItem {
        kind: Kind::Row,
        label: label.memo(),
        lead: create_memo(String::new),
        glyph: create_memo(|| None),
        glyph_color: create_memo(|| None),
        detail: create_memo(String::new),
        checked: create_memo(|| None),
        radio: false,
        shortcut: create_memo(String::new),
        disabled: create_memo(|| false),
        danger: create_memo(|| false),
        separated: create_memo(|| false),
        depth: create_memo(|| None),
        expanded: Binding::new(None, Callback::empty()),
        page: false,
        then: MenuThen::Close,
        test_id: None,
        action: None,
        on_click: Callback::default(),
        children,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Focus {
    Away,
    Root,
    Back,
    Row(usize),
    Tile(usize, usize),
}

#[derive(Clone, Copy, Default)]
pub struct MenuParent(Option<Callback<()>>);

impl MenuParent {
    fn is_some(&self) -> bool {
        self.0.is_some()
    }

    fn leave(&self) {
        if let Some(leave) = self.0 {
            leave.call(());
        }
    }
}

struct Submenu {
    open: Signal<bool>,
    content: NodeRef,
}

impl Submenu {
    fn new() -> Self {
        let open = create_signal(false);
        Self {
            open,
            content: NodeRef::new(),
        }
    }
}

struct Tile {
    button: NodeRef,
}

struct Row {
    button: NodeRef,
    item: Rc<MenuItem>,
    submenu: Submenu,
    tiles: Stored<RefCell<Vec<Tile>>>,
}

impl Row {
    fn has_children(&self) -> bool {
        self.item.opens()
    }
}

/// Where the pointer is in one menu level: the item it is over, where it was
/// last, and the item waiting to take over once the pointer settles on it.
#[derive(Default)]
struct Intent {
    over: Option<Focus>,
    last: Option<Pos2>,
    left_at: Option<Instant>,
    pending: Option<Focus>,
    timer: Option<Timer>,
}

/// One level of a menu, which the [`MenuContent`] placed in it lists: a menu's own items, a
/// submenu's or a page's.
#[derive(Clone)]
pub(crate) struct Level {
    pub(crate) items: Run<MenuItem>,
    /// Whether the keyboard is in the list.
    pub(crate) active: Prop<bool>,
    /// Whether it starts on the first item however it opened, rather than on the list itself
    /// when the pointer opened it.
    focus_first: bool,
    /// A page's title and its back row's test id.
    title: Option<(Memo<String>, Prop<String>)>,
    parent: MenuParent,
    pub(crate) on_select: Callback<MenuThen>,
    /// Filled with the list.
    pub(crate) list: NodeRef,
}

impl Level {
    pub(crate) fn new(
        items: Run<MenuItem>,
        active: Prop<bool>,
        on_select: Callback<MenuThen>,
    ) -> Self {
        Self {
            items,
            active,
            focus_first: false,
            title: None,
            parent: MenuParent::default(),
            on_select,
            list: NodeRef::new(),
        }
    }
}

/// `content` with `level` as the level the `MenuContent` it places lists.
#[component]
pub(crate) fn MenuLevel(level: Level, content: Build<NodeId>) -> NodeId {
    provide_context(level);
    content.call()
}

#[derive(Clone, Copy)]
struct MenuContentRoot {
    rows: Stored<RefCell<Vec<Row>>>,
    items: Stored<Run<MenuItem>>,
    root: NodeRef,
    back: NodeRef,
    page_content: NodeRef,
    /// The keyboard among the list's own node (`Focus::Root`, first) and its items; `None`
    /// is `Focus::Away`.
    roving: Roving<Focus>,
    page: Signal<Option<usize>>,
    /// What the page open slides on, where pages do.
    slide: StoredCell<Option<ComponentRef<BackSlideApi>>>,
    parent: MenuParent,
    title: Option<Memo<String>>,
    title_test_id: Stored<Prop<String>>,
    /// The face of a submenu beside its row, once `MenuItems` is given one.
    sub: StoredCell<Option<BuildFn<NodeId>>>,
    glyphs: Memo<bool>,
    on_select: Callback<MenuThen>,
    intent: Stored<RefCell<Intent>>,
    typeahead: Stored<RefCell<Typeahead>>,
}

impl MenuContentRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>().unwrap_or_else(|| panic!("a `{part}` is placed in a `MenuContent`"))
    }

    fn slide(self) -> Option<BackSlideApi> {
        self.slide.get()?.try_get()
    }

    /// Whether a page slides off this list, whose rows are not to be gone through yet.
    fn page_leaves(self) -> bool {
        self.slide().is_some_and(|slide| slide.leaving())
    }

    /// Goes back to what this list was opened from. A page that still slides off it has left.
    fn leave(self) {
        if let Some(slide) = self.slide() {
            slide.end();
        }
        self.parent.leave();
    }
}

/// The items of the menu it is placed in, or of the submenu or page: its face lays out a
/// [`MenuBack`] and a [`MenuItems`], and is built again for each page. `slide` is the face of a page
/// that slides in over the list and back out, a `BackSlide` of what it is handed ([`MenuPages`]);
/// without one a page takes the list's place at once.
///
/// The keyboard of every menu, popup and submenu: one Tab stop, which Tab stays
/// on while the menu is open. Up/Down move between items and wrap; Home/End
/// reach the first and last. In a grid of tiles the arrows move by a tile and a
/// row. Right opens an item's submenu and focuses its first item, or expands an
/// inline group and then moves into it; Left collapses an expanded group, moves
/// to its parent row, or else closes the submenu and refocuses the item that
/// opened it. Escape closes one submenu level at a time. Typing letters moves to
/// the next enabled item whose label starts with them (`Typeahead`).
///
/// The pointer highlights a row as it reaches it, but a submenu opens only once
/// the pointer has stayed on its row for `SUBMENU_DELAY`, and an open submenu
/// gives way to another row after the same delay. While the pointer heads for the
/// open submenu (each move stays inside the triangle from where it was to the
/// submenu's near edge) the rows it crosses wait for it to rest `SUBMENU_GRACE`.
#[component]
pub fn MenuContent(
    #[prop(default = ComponentRef::new())] api: ComponentRef<MenuContentApi>,
    slide: Option<RenderFn<MenuPages, NodeId>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    let Level {
        items,
        active,
        focus_first,
        title,
        parent,
        on_select,
        list,
    } = use_context::<Level>().expect("a `MenuContent` is placed in a `Menu`");
    let titled = title.is_some();
    let (title, title_test_id) = title.unzip();
    let page = create_signal(None::<usize>);
    let rows: Stored<RefCell<Vec<Row>>> = store(RefCell::default());
    let stops = {
        let items = items.clone();
        create_memo(move || {
            let items = items.items();
            let mut stops = vec![Focus::Root];
            if titled {
                stops.push(Focus::Back);
            }
            for (index, item) in items.iter().enumerate() {
                match item.kind {
                    Kind::Row | Kind::Note => stops.push(Focus::Row(index)),
                    Kind::Caption => {}
                    Kind::Grid => {
                        let count = item.children.items().len();
                        stops.extend((0..count).map(|tile| Focus::Tile(index, tile)));
                    }
                }
            }
            stops
        })
    };
    let roving = Roving::new(
        stops,
        create_memo(|| None),
        RovingOptions {
            disabled: Some(Func::new(move |at: Focus| stop_disabled(rows, at))),
            focus_disabled: true,
            focus: RovingFocus::Controlled,
            ..RovingOptions::default()
        },
    );
    let state = MenuContentRoot {
        rows,
        items: store(items.clone()),
        root: NodeRef::new(),
        back: NodeRef::new(),
        page_content: NodeRef::new(),
        roving,
        page,
        slide: StoredCell::new(None),
        parent,
        title,
        title_test_id: store(title_test_id.unwrap_or(Prop::Static(String::new()))),
        sub: StoredCell::new(None),
        glyphs: create_memo(move || {
            titled
                || items.items().iter().any(|item| {
                    item.is_row()
                        && (item.glyph.with(Option::is_some) || item.checked.with(Option::is_some))
                })
        }),
        on_select,
        intent: store(RefCell::default()),
        typeahead: store(RefCell::default()),
    };
    provide_context(state);
    let timer = create_timer(move || {
        settle_intent(state);
        None
    });
    state.intent.value().borrow_mut().timer = Some(timer);
    api.fill(MenuContentApi(state));
    // Where the keyboard was in a page that began to leave, which it has again if the page stays.
    let was_at = StoredCell::new(None::<Focus>);
    if titled {
        create_effect(move || {
            if let Some(at) = roving.focused().filter(|at| *at != Focus::Back) {
                was_at.set(Some(at));
            }
        });
    }
    let active_focus = active.map(move |active| match (active, was_at.get()) {
        (false, _) => Focus::Away,
        (true, Some(at)) => at,
        (true, None) => first_focus(state, focus_first || focus_visible()),
    });
    create_effect(move || {
        let focus_now = active_focus.get();
        if focus_now == Focus::Away {
            page.set(None);
        }
        set_focus(state, focus_now);
    });
    let root_is_stop = roving.is_tab_stop(&Focus::Root);
    let root_tab_stop = create_memo(move || root_is_stop.get() && page.with(Option::is_none));
    component_accessibility(create_memo(move || match title {
        Some(title) => {
            let mut node = Node::new(Role::Group);
            node.set_label(title.get());
            node
        }
        None => Node::new(Role::Menu),
    }));
    let built = view! {
        <List spacing=0.0>
            <Interactive
                focusable=true
                @node_ref={&state.root}
                tab_stop={root_tab_stop}
                focused={roving.is_focused(&Focus::Root)}
                on_focus_change={move |has_focus: bool| {
                    // The root taking the keyboard back (a submenu closing) leaves the
                    // focus to whichever item the list has sent it to.
                    if !has_focus {
                        roving.track(&Focus::Root, false);
                    }
                }}
                on_key={move |press: KeyPress| key(state, Focus::Root, press)}
                on_text={move |text: String| typeahead(state, Focus::Root, &text)}
            />
            {match slide {
                Some(slide) => view! {
                    <SlidingPages state content slide />
                },
                None => view! {
                    <List spacing=0.0>
                        <Show
                            value={page}
                            fallback={move || content.call()}
                        >|index: ReadSignal<usize>| {
                            let index = index.get_untracked();
                            let leave = Callback::new(move |()| {
                                state.page.set(None);
                                set_focus(state, Focus::Row(index));
                            });
                            steps_back(true, leave);
                            view! {
                                <MenuPage state index stays=true leave content />
                            }
                        }</Show>
                    </List>
                },
            }}
        </List>
    };
    list.fill(built);
    built
}

/// What the `slide` of a [`MenuContent`] builds a `BackSlide` of, which `steps` back.
pub struct MenuPages {
    pub api: ComponentRef<BackSlideApi>,
    /// The list the page was opened from, behind it.
    pub list: BuildFn<NodeId>,
    pub page: NodeId,
    pub on_back: Callback<()>,
    pub on_slide: Callback<Option<PageMove>>,
}

/// A menu's list, or the page opened from it, which slides in over it and back out. While it does,
/// they are together as high as lies between the two, by how much of the list the page covers. The
/// list is kept beneath a page, so it comes back as it was, and each is scrolled in the sheet around
/// them as it was: while they slide the sheet is at its top, and they are shifted instead.
#[component]
fn SlidingPages(
    state: MenuContentRoot,
    content: BuildFn<NodeId>,
    slide: RenderFn<MenuPages, NodeId>,
) -> NodeId {
    let moves = create_signal(None::<PageMove>);
    let (list_height, page_height) = (create_signal(0.0_f32), create_signal(0.0_f32));
    let (list_past, page_past) = (create_signal(0.0_f32), create_signal(0.0_f32));
    let sheet = sheet_pages();
    let room = move || sheet.map_or(f32::INFINITY, |sheet| sheet.room.get());
    let take = move || sheet.map_or(0.0, |sheet| sheet.take.call(()));
    // Scrolls the sheet to where the one that stays was, as far as it still goes.
    let give = move |past: Signal<f32>, height: Signal<f32>| {
        if let Some(sheet) = sheet {
            untrack(|| {
                let most = (height.get() - room()).max(0.0);
                sheet.give.call(past.get().min(most));
            });
        }
        past.set(0.0);
    };
    let height = create_memo(move || match moves.get() {
        None => Extent::INTRINSIC,
        Some(moves) => {
            let list = list_height.get().min(room());
            // Not laid out yet, it covers nothing either.
            let page = Some(page_height.get().min(room())).filter(|page| *page > 0.0);
            Extent::px(list + (page.unwrap_or(list) - list) * moves.cover)
        }
    });
    let list = BuildFn::new(move || {
        view! {
            <List spacing=0.0>
                <Frame translate={move || vec2(0.0, -list_past.get())}>
                    <Kept>||
                        <Measured height=list_height content />
                    </Kept>
                </Frame>
            </List>
        }
    });
    // A page that went without sliding, as the menu closed, gave nothing back.
    create_effect(move || {
        if state.page.with(Option::is_none) {
            list_past.set(0.0);
        }
    });
    view! {
        <Frame height clip={move || moves.with(Option::is_some)}>
            <List spacing=0.0>
                <KeepAlive>
                    <Dynamic
                        value={state.page}
                        fallback={move || list.call()}
                    >|index: usize| {
                        // One opened over a page that slides out finds the list shifted already.
                        let over = moves.with_untracked(Option::is_some);
                        let arriving = StoredCell::new(true);
                        let api = ComponentRef::<BackSlideApi>::new();
                        state.slide.set(Some(api));
                        let stays = create_signal(true);
                        // The way back taken again as the page leaves is the list's own.
                        let leave = Callback::new(move |()| match api.get().end() {
                            true => state.leave(),
                            false => {
                                api.get().go_back();
                            }
                        });
                        on_cleanup(move || {
                            moves.set(None);
                            page_height.set(0.0);
                            page_past.set(0.0);
                        });
                        create_effect(move || {
                            if !over {
                                list_past.set(take());
                            }
                            api.get().arrive();
                            arriving.set(false);
                        });
                        let page = BuildFn::new(move || view! {
                            <MenuPage state index stays leave content slide={slide} />
                        });
                        slide.call(MenuPages {
                            api,
                            list,
                            page: view! {
                                <List spacing=0.0>
                                    <Frame translate={move || vec2(0.0, -page_past.get())}>
                                        <Measured height=page_height content=page />
                                    </Frame>
                                </List>
                            },
                            on_back: Callback::new(move |()| {
                                // Unless another was opened from the list as this one slid off it.
                                if state.page.get_untracked() == Some(index) {
                                    state.page.set(None);
                                    set_focus(state, Focus::Row(index));
                                }
                            }),
                            on_slide: Callback::new(move |moving: Option<PageMove>| {
                                let shown = state.page.get_untracked();
                                if shown.is_some_and(|shown| shown != index) {
                                    return;
                                }
                                // The keyboard goes with what the person goes to: to the list, whose
                                // rows the sheet may be too low to show yet.
                                if moving.is_some() {
                                    let leaving = api.try_get().is_some_and(|api| api.leaving());
                                    if leaving && stays.get_untracked() {
                                        set_focus(state, Focus::Root);
                                    }
                                    stays.set(!leaving);
                                }
                                let moved = moves.with_untracked(Option::is_some);
                                match (moved, moving.is_some()) {
                                    (false, true) if !arriving.get() => page_past.set(take()),
                                    (true, false) if shown.is_some() => give(page_past, page_height),
                                    (true, false) => give(list_past, list_height),
                                    _ => {}
                                }
                                moves.set(moving);
                            }),
                        })
                    }</Dynamic>
                </KeepAlive>
            </List>
        </Frame>
    }
}

/// What `content` builds, whose height, as an item of a list, it writes, and leaves as it was while
/// that is not laid out.
#[component]
fn Measured(height: Signal<f32>, content: BuildFn<NodeId>) -> NodeId {
    let node = content.call();
    let measured = measure(node);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            untrack(|| height.set(measured.height()));
        }
    });
    node
}

/// Item `index`'s children, until the way back is taken, which asks `leave`. The keyboard is in them
/// while the page `stays`.
#[component]
fn MenuPage(
    state: MenuContentRoot,
    index: usize,
    stays: Prop<bool>,
    leave: Callback<()>,
    content: BuildFn<NodeId>,
    slide: Option<RenderFn<MenuPages, NodeId>>,
) -> NodeId {
    let item = state.rows.value().borrow()[index].item.clone();
    let title_test_id = match item.test_id.clone() {
        None => Prop::Static(String::new()),
        Some(Prop::Static(id)) => Prop::Static(format!("{id}.back")),
        Some(id) => Prop::dynamic(move || format!("{}.back", id.get())),
    };
    let level = Level {
        items: item.children.clone(),
        active: stays,
        focus_first: true,
        title: Some((item.spoken(), title_test_id)),
        parent: MenuParent(Some(leave)),
        on_select: state.on_select,
        list: state.page_content,
    };
    view! {
        <MenuLevel
            level
            content={move || view! {
                <MenuContent content slide={slide} />
            }}
        />
    }
}

/// The row that leads back from the page its [`MenuContent`] shows, named for it; nothing in a
/// list that is no page.
#[component]
pub fn MenuBack(
    #[prop(children)] face: RenderFn<MenuRowHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let state = MenuContentRoot::of("MenuBack");
    view! {
        <Show value={move || state.title}>|title: ReadSignal<Memo<String>>|
            <MenuBackRow state title={title.get_untracked()} face />
        </Show>
    }
}

#[component]
fn MenuBackRow(
    state: MenuContentRoot,
    title: Memo<String>,
    face: RenderFn<MenuRowHandle, NodeId>,
) -> NodeId {
    let leave = Callback::new(move |()| state.leave());
    let pointed = Pointed::default();
    let watched = pointed.clone();
    let entry = move |handle: CompositeEntryHandle| {
        watched.watch(state, Focus::Back, handle.pointed);
        face.call(MenuRowHandle {
            pointed: handle.pointed,
            active: handle.active.into_prop(),
            focused: handle.focused,
            mark: create_memo(|| MenuMark::Back),
            ..quiet_handle(MenuRowKind::Back, title.into_prop())
        })
    };
    let built = view! {
        <MenuEntry
            @node_ref={&state.back}
            roving={state.roving}
            item_key={Focus::Back}
            label={title}
            face={entry}
            on_click={leave}
            on_hover_move={move |press: PointerPress| pointed.moved(state, Focus::Back, &press)}
            on_key={move |press: KeyPress| key(state, Focus::Back, press)}
            on_text={move |text: String| typeahead(state, Focus::Back, &text)}
        />
    };
    let test_id = (*state.title_test_id.value()).clone();
    if !matches!(&test_id, Prop::Static(id) if id.is_empty()) {
        bind_test_id(built, test_id);
    }
    built
}

fn quiet() -> ReadSignal<bool> {
    create_signal(false).read_only()
}

fn quiet_handle(kind: MenuRowKind, label: Prop<String>) -> MenuRowHandle {
    MenuRowHandle {
        kind,
        label,
        lead: Prop::Static(String::new()),
        glyph: Prop::Static(None),
        glyph_color: Prop::Static(None),
        detail: Prop::Static(String::new()),
        checked: Prop::Static(None),
        radio: false,
        mark: create_memo(|| MenuMark::None),
        end_mark: create_memo(|| false),
        shortcut: Prop::Static(String::new()),
        disabled: Prop::Static(false),
        danger: Prop::Static(false),
        separated: Prop::Static(false),
        has_submenu: Prop::Static(false),
        depth: Prop::Static(None),
        expanded: Prop::Static(None),
        toggle: Callback::default(),
        pointed: quiet(),
        active: Prop::Static(false),
        focused: quiet(),
    }
}

/// `item`'s handle, in a list whose rows leave room for marks if `marks`.
fn item_handle(
    kind: MenuRowKind,
    item: &Rc<MenuItem>,
    handle: &CompositeEntryHandle,
    marks: Prop<bool>,
) -> MenuRowHandle {
    let toggled = item.clone();
    let (glyph, checked) = (item.glyph, item.checked);
    MenuRowHandle {
        kind,
        label: item.label.into_prop(),
        lead: item.lead.into_prop(),
        glyph: glyph.into_prop(),
        glyph_color: item.glyph_color.into_prop(),
        detail: item.detail.into_prop(),
        checked: checked.into_prop(),
        radio: item.radio,
        mark: create_memo(move || match (glyph.get(), checked.get()) {
            (Some(glyph), _) => MenuMark::Glyph(glyph),
            (None, Some(true)) => MenuMark::Checked,
            (None, Some(false)) => MenuMark::Blank,
            (None, None) if marks.get() => MenuMark::Blank,
            (None, None) => MenuMark::None,
        }),
        end_mark: create_memo(move || checked.get() == Some(true) && glyph.with(Option::is_some)),
        shortcut: item.shortcut.into_prop(),
        disabled: item.disabled.into_prop(),
        danger: item.danger.into_prop(),
        separated: item.separated.into_prop(),
        has_submenu: Prop::Static(false),
        depth: item.depth.into_prop(),
        expanded: item.expanded.into_prop(),
        toggle: Callback::new(move |()| toggled.toggle()),
        pointed: handle.pointed,
        active: handle.active.into_prop(),
        focused: handle.focused,
    }
}

/// The items of the [`MenuContent`] it is placed in, each drawn by `face`: rows, captions, and
/// grids whose face places their [`MenuTiles`]. `sub` is the face of a row's submenu, opened
/// beside the row, which places a `MenuContent` of its own; without one every submenu opens as a
/// page in the list's place, as in a sheet.
#[component]
pub fn MenuItems(
    sub: Option<BuildFn<NodeId>>,
    #[prop(children)] face: RenderFn<MenuRowHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let state = MenuContentRoot::of("MenuItems");
    state.sub.set(sub);
    state.items.value().build_each(
        state.rows,
        |_, item| Row {
            button: NodeRef::new(),
            item,
            submenu: Submenu::new(),
            tiles: store(RefCell::default()),
        },
        move |index| {
            let kind = state.rows.value().borrow()[index].item.kind;
            match kind {
                Kind::Row | Kind::Note => view! {
                    <MenuRow state={state} index face />
                },
                Kind::Caption | Kind::Grid => view! {
                    <MenuStill state={state} index face />
                },
            }
        },
    )
}

/// Which grid a [`MenuTiles`] is placed in.
#[derive(Clone, Copy)]
struct GridAt(usize);

/// A caption or a grid, which takes no focus itself.
#[component]
fn MenuStill(
    state: MenuContentRoot,
    index: usize,
    face: RenderFn<MenuRowHandle, NodeId>,
) -> NodeId {
    let item = state.rows.value().borrow()[index].item.clone();
    let kind = match item.kind {
        Kind::Grid => MenuRowKind::Grid,
        Kind::Row | Kind::Note | Kind::Caption => MenuRowKind::Caption,
    };
    provide_context(GridAt(index));
    let built = face.call(MenuRowHandle {
        separated: item.separated.into_prop(),
        ..quiet_handle(kind, item.label.into_prop())
    });
    if let Some(test_id) = item.test_id.clone() {
        bind_test_id(built, test_id);
    }
    built
}

/// The tiles of the grid whose face it is placed in, each drawn by `face`.
#[component]
pub fn MenuTiles(
    #[prop(children)] face: RenderFn<MenuRowHandle, NodeId>,
) -> DynamicSegment<GridCell> {
    let state = MenuContentRoot::of("MenuTiles");
    let GridAt(index) =
        use_context().expect("a `MenuTiles` is placed in the face of a `MenuRowKind::Grid`");
    let (item, tiles) = {
        let rows = state.rows.value();
        let rows = rows.borrow();
        (rows[index].item.clone(), rows[index].tiles)
    };
    item.children.build_each(
        tiles,
        |_, _| Tile {
            button: NodeRef::new(),
        },
        move |tile| {
            view! {
                <MenuTile state={state} index tile face />
            }
        },
    )
}

#[component]
fn MenuTile(
    state: MenuContentRoot,
    index: usize,
    tile: usize,
    face: RenderFn<MenuRowHandle, NodeId>,
) -> NodeId {
    let (grid, button) = {
        let rows = state.rows.value();
        let rows = rows.borrow();
        let held = &rows[index];
        let button = held.tiles.value().borrow()[tile].button;
        (held.item.clone(), button)
    };
    let item = grid.children.get_untracked()[tile].clone();
    let at = Focus::Tile(index, tile);
    let test_id = item.test_id.clone();
    let shown = item.clone();
    let pointed = Pointed::default();
    let watched = pointed.clone();
    let entry = move |handle: CompositeEntryHandle| {
        watched.watch(state, at, handle.pointed);
        let kind = MenuRowKind::Tile;
        face.call(item_handle(kind, &shown, &handle, Prop::Static(false)))
    };
    let chosen = item.clone();
    let built = view! {
        <MenuEntry
            @node_ref=&button
            roving={state.roving}
            item_key=at
            label={item.label}
            description={item.detail}
            checked={item.checked}
            radio={item.radio}
            level={item.depth}
            expanded={item.expanded}
            face={entry}
            on_click={move || choose(state, &chosen)}
            on_hover_move={move |press: PointerPress| pointed.moved(state, at, &press)}
            on_key={move |press: KeyPress| key(state, at, press)}
            on_text={move |text: String| typeahead(state, at, &text)}
        />
    };
    if let Some(test_id) = test_id {
        bind_test_id(built, test_id);
    }
    built
}

#[component]
fn MenuRow(state: MenuContentRoot, index: usize, face: RenderFn<MenuRowHandle, NodeId>) -> NodeId {
    let (item, button, open, content_ref) = {
        let rows = state.rows.value();
        let rows = rows.borrow();
        let held = &rows[index];
        (
            held.item.clone(),
            held.button,
            held.submenu.open,
            held.submenu.content,
        )
    };
    let at = Focus::Row(index);
    let spoken = item.spoken();
    let test_id = item.test_id.clone();
    let children = item.children.clone();
    let sub = state.sub.get().filter(|_| !item.page);
    let has_children = create_memo({
        let children = children.clone();
        move || !children.is_empty()
    });
    let shown = item.clone();
    let pointed = Pointed::default();
    let watched = pointed.clone();
    let entry = move |handle: CompositeEntryHandle| {
        watched.watch(state, at, handle.pointed);
        let kind = match shown.kind {
            Kind::Note => MenuRowKind::Note,
            _ => MenuRowKind::Row,
        };
        face.call(MenuRowHandle {
            active: Prop::dynamic(move || handle.active.get() || state.page.get() == Some(index)),
            has_submenu: has_children.into_prop(),
            ..item_handle(kind, &shown, &handle, state.glyphs.into_prop())
        })
    };
    let chosen = item.clone();

    let built = view! {
        <List spacing=0.0>
            <MenuEntry
                @node_ref=&button
                roving={state.roving}
                item_key=at
                label={spoken}
                description={item.detail}
                checked={item.checked}
                radio={item.radio}
                level={item.depth}
                expanded={item.expanded}
                face={entry}
                on_click={move || {
                    if chosen.disabled.get_untracked() {
                        return;
                    }
                    cancel_intent(state);
                    if chosen.opens() {
                        close_sibling_submenus(state, Some(index));
                    }
                    if !open_submenu(state, index) {
                        choose(state, &chosen);
                    }
                }}
                on_hover_move={move |press: PointerPress| pointed.moved(state, at, &press)}
                on_key={move |press: KeyPress| key(state, at, press)}
                on_text={move |text: String| typeahead(state, at, &text)}
            />
            <Show
                value={move || sub.filter(|_| has_children.get())}
            >|sub: ReadSignal< BuildFn<NodeId>, >| {
                let sub = sub.get_untracked();
                let level = Level {
                    items: children.clone(),
                    active: open.into_prop(),
                    focus_first: true,
                    title: None,
                    parent: MenuParent(Some(Callback::new(move |()| {
                        open.set(false);
                        set_focus(state, Focus::Row(index));
                    }))),
                    on_select: state.on_select,
                    list: content_ref,
                };
                view! {
                    <Overlay
                        anchor=button
                        placement=Placement::RIGHT_START
                        bounds={popup_area()}
                        open={open}
                        on_dismiss={move |_: Dismiss| open.set(false)}
                        content={move || view! {
                            <MenuLevel level={level.clone()} content={move || sub.call()} />
                        }}
                    />
                }
            }</Show>
        </List>
    };
    if let Some(test_id) = test_id {
        bind_test_id(button.get(), test_id);
    }
    built
}

fn choose(state: MenuContentRoot, item: &MenuItem) {
    if item.disabled.get_untracked() {
        return;
    }
    state.on_select.call(item.then);
    if let Some(action) = &item.action {
        action.run();
    }
    item.on_click.call(());
    if item.then == MenuThen::Back {
        state.leave();
    }
}

/// An item's button's `pointed`: the pointer moved onto it, not an item that
/// arrived under a resting pointer (a submenu opening there).
#[derive(Clone, Default)]
struct Pointed(Rc<Cell<Option<ReadSignal<bool>>>>);

impl Pointed {
    fn watch(&self, state: MenuContentRoot, at: Focus, pointed: ReadSignal<bool>) {
        self.0.set(Some(pointed));
        let mut was_pointed = false;
        create_effect(move || {
            let pointing = pointed.get();
            if was_pointed && !pointing {
                leave(state, at);
            }
            was_pointed = pointing;
        });
    }

    fn moved(&self, state: MenuContentRoot, at: Focus, press: &PointerPress) {
        if !press.touch && self.0.get().is_some_and(|pointed| pointed.get_untracked()) {
            pointer_at(state, at, press);
        }
    }
}

fn pointer_at(state: MenuContentRoot, at: Focus, press: &PointerPress) {
    let (from, entered, pending) = {
        let intent = state.intent.value();
        let mut intent = intent.borrow_mut();
        // Off every item for longer than a gap between rows takes: where the
        // pointer left says nothing of where it heads now.
        let away = intent.over.is_none()
            && intent
                .left_at
                .is_some_and(|left| input_time().duration_since(left) > SUBMENU_DELAY);
        let from = intent.last.replace(press.pos).filter(|_| !away);
        intent.left_at = None;
        let entered = intent.over != Some(at);
        intent.over = Some(at);
        (from, entered, intent.pending)
    };
    if !entered && pending != Some(at) {
        return;
    }
    let open = open_row(state);
    if open.is_some_and(|open| Focus::Row(open) == at) {
        cancel_intent(state);
        return;
    }
    let heading =
        open.is_some_and(|open| from.is_some_and(|from| heading_into(state, open, from, press)));
    let delay = match (open, heading) {
        (Some(_), true) => SUBMENU_GRACE,
        (Some(_), false) => SUBMENU_DELAY,
        (None, _) if cascades(state, at) => {
            if entered {
                focus_on(state, at);
            }
            SUBMENU_DELAY
        }
        (None, _) => {
            cancel_intent(state);
            focus_on(state, at);
            return;
        }
    };
    let intent = state.intent.value();
    let mut intent = intent.borrow_mut();
    intent.pending = Some(at);
    let Some(timer) = intent.timer else {
        return;
    };
    drop(intent);
    match entered || heading {
        true => timer.restart(delay),
        false => timer.start(delay),
    }
}

fn settle_intent(state: MenuContentRoot) {
    let ready = {
        let intent = state.intent.value();
        let mut intent = intent.borrow_mut();
        let pending = intent.pending.take();
        pending.filter(|at| intent.over == Some(*at))
    };
    if let Some(at) = ready {
        hover(state, at);
    }
}

fn cancel_intent(state: MenuContentRoot) {
    let intent = state.intent.value();
    let mut intent = intent.borrow_mut();
    intent.pending = None;
    if let Some(timer) = intent.timer {
        timer.stop();
    }
}

fn open_row(state: MenuContentRoot) -> Option<usize> {
    state
        .rows
        .value()
        .borrow()
        .iter()
        .position(|row| row.submenu.open.get_untracked())
}

fn cascades(state: MenuContentRoot, at: Focus) -> bool {
    let Focus::Row(index) = at else {
        return false;
    };
    state
        .rows
        .value()
        .borrow()
        .get(index)
        .is_some_and(|row| row.has_children() && !row.item.page && state.sub.get().is_some())
}

/// Whether the pointer, moving from `from` to where `press` is, stays inside the
/// triangle from `from` to the near edge of row `open`'s submenu: on its way there
/// across the rows between. A submenu in another window than its row (a layer
/// escaped into a window of its own) shares no coordinates with it, so the
/// triangle is off there and only the delays apply.
fn heading_into(state: MenuContentRoot, open: usize, from: Pos2, press: &PointerPress) -> bool {
    let content = state
        .rows
        .value()
        .borrow()
        .get(open)
        .and_then(|row| row.submenu.content.try_get());
    let Some(content) = content.filter(|content| window_of(*content) == press.window) else {
        return false;
    };
    let Some(rect) = window_rect(content) else {
        return false;
    };
    let to = press.pos;
    let edge = match from.x {
        x if x <= rect.min.x => rect.min.x,
        x if x >= rect.max.x => rect.max.x,
        _ => return false,
    };
    if (edge - to.x).abs() >= (edge - from.x).abs() {
        return false;
    }
    let (top, bottom) = (Pos2::new(edge, rect.min.y), Pos2::new(edge, rect.max.y));
    let side = |a: Pos2, b: Pos2| (b.x - a.x) * (to.y - a.y) - (b.y - a.y) * (to.x - a.x);
    let sides = [side(from, top), side(top, bottom), side(bottom, from)];
    sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
}

fn open_submenu(state: MenuContentRoot, index: usize) -> bool {
    let rows = state.rows.value();
    let rows = rows.borrow();
    let Some(row) = rows.get(index) else {
        return false;
    };
    if !row.has_children() {
        return false;
    }
    let enabled = !row.item.disabled.get_untracked();
    let page = row.item.page || state.sub.get().is_none();
    let submenu = row.submenu.open;
    drop(rows);
    match (enabled, page) {
        (false, _) => {}
        (true, true) => {
            set_focus(state, Focus::Away);
            match state.page.get_untracked() == Some(index) {
                true => {
                    if let Some(slide) = state.slide() {
                        slide.stay();
                    }
                }
                false => state.page.set(Some(index)),
            }
        }
        (true, false) => submenu.set(true),
    }
    true
}

fn close_sibling_submenus(state: MenuContentRoot, index: Option<usize>) {
    let rows = state.rows.value();
    let rows = rows.borrow();
    let closing: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(other, _)| Some(*other) != index)
        .map(|(_, row)| row.submenu.open)
        .collect();
    drop(rows);
    for submenu in closing {
        submenu.set(false);
    }
}

fn hover(state: MenuContentRoot, at: Focus) {
    if let Focus::Row(index) = at
        && cascades(state, at)
    {
        close_sibling_submenus(state, Some(index));
        open_submenu(state, index);
        return;
    }
    focus_on(state, at);
}

fn leave(state: MenuContentRoot, at: Focus) {
    let waiting = {
        let intent = state.intent.value();
        let mut intent = intent.borrow_mut();
        if intent.over == Some(at) {
            intent.over = None;
            intent.left_at = Some(input_time());
        }
        intent.pending == Some(at)
    };
    if waiting {
        cancel_intent(state);
    }
    let open = match at {
        Focus::Row(index) => state
            .rows
            .value()
            .borrow()
            .get(index)
            .is_some_and(|row| row.submenu.open.get_untracked()),
        _ => false,
    };
    if !open && focus_of(state) == at {
        set_focus(state, Focus::Root);
    }
}

fn focus_on(state: MenuContentRoot, at: Focus) {
    let index = match at {
        Focus::Row(index) => Some(index),
        _ => None,
    };
    close_sibling_submenus(state, index);
    set_focus(state, at);
}

/// Where the keyboard is in the list, read untracked.
fn focus_of(state: MenuContentRoot) -> Focus {
    untrack(|| state.roving.focused()).unwrap_or(Focus::Away)
}

fn set_focus(state: MenuContentRoot, at: Focus) {
    state.roving.focus(match at {
        Focus::Away => None,
        at => Some(at),
    });
}

/// Whether the item at `at` is disabled, read tracked: it still takes the focus, as a
/// menu's disabled items do, but not presses or typing.
fn stop_disabled(rows: Stored<RefCell<Vec<Row>>>, at: Focus) -> bool {
    let item = rows.with(|rows| {
        let rows = rows.borrow();
        match at {
            Focus::Row(index) => rows.get(index).map(|row| row.item.clone()),
            Focus::Tile(index, tile) => rows
                .get(index)
                .and_then(|row| row.item.children.get_untracked().get(tile).cloned()),
            _ => None,
        }
    });
    item.is_some_and(|item| item.disabled.get())
}

/// One item of a menu (a row, a tile, a page's back row): a `CompositeEntry` on its list's
/// `Roving`, read as a menu item, a checkbox or a radio item by `checked` and `radio`. It
/// hears the pointer move over it (`on_hover_move`), for the submenu delay and grace
/// (`heading_into`), and what is typed (`on_text`), for the menu's typeahead.
#[component]
pub fn MenuEntry<K>(
    roving: Roving<K>,
    item_key: K,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    /// Whether a checkbox or radio item is checked; `None` for a plain item. `Some` or `None`
    /// for the entry's life: its role is read once, when it is built.
    #[prop(default = None)]
    checked: Prop<Option<bool>>,
    #[prop(default = false)] radio: bool,
    /// Its depth in an inline group, from 0.
    #[prop(default = None)]
    level: Prop<Option<usize>>,
    #[prop(default = None)] expanded: Prop<Option<bool>>,
    on_click: Callback<()>,
    on_key: Callback<KeyPress, bool>,
    on_text: Callback<String>,
    on_hover_move: Callback<PointerPress>,
    #[prop(children)] face: Option<Render<CompositeEntryHandle, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + std::hash::Hash + 'static,
{
    let checked = checked.memo();
    let role = match (untrack(|| checked.get()).is_some(), radio) {
        (false, _) => Role::MenuItem,
        (true, true) => Role::MenuItemRadio,
        (true, false) => Role::MenuItemCheckBox,
    };
    view! {
        <CompositeEntry
            roving
            item_key
            role
            label
            description
            toggled={move || checked.get()}
            expanded
            level={move || level.get().map(|depth| depth + 1)}
            cursor=beui_view::types::CursorIcon::PointingHand
            on_click
            on_key
            on_text
            on_hover_move
            face
        />
    }
}

struct Stops {
    stops: Vec<Focus>,
    grids: Vec<(usize, usize)>,
}

impl Stops {
    /// The list's items as its `Roving` keys them, without its own node, and its grids.
    fn of(state: MenuContentRoot) -> Self {
        let stops: Vec<Focus> = state
            .roving
            .keys()
            .get_untracked()
            .into_iter()
            .filter(|stop| *stop != Focus::Root)
            .collect();
        let items = state.items.with(|items| items.get_untracked());
        let grids = items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| match item.kind {
                Kind::Grid => Some((index, item.children.get_untracked().len())),
                Kind::Row | Kind::Note | Kind::Caption => None,
            })
            .collect();
        Self { stops, grids }
    }

    /// How many tiles the grid at `index` holds.
    fn tiles(&self, index: usize) -> usize {
        self.grids
            .iter()
            .find(|(grid, _)| *grid == index)
            .map_or(0, |(_, count)| *count)
    }

    fn position(&self, at: Focus) -> Option<usize> {
        self.stops.iter().position(|stop| *stop == at)
    }

    fn entering(&self, stop: Focus, from_below: bool) -> Focus {
        match stop {
            Focus::Tile(index, _) if from_below => {
                let count = self.tiles(index);
                Focus::Tile(
                    index,
                    (count.saturating_sub(1) / GRID_COLUMNS) * GRID_COLUMNS,
                )
            }
            stop => stop,
        }
    }

    fn first(&self) -> Option<Focus> {
        self.stops.first().copied()
    }

    fn last(&self) -> Option<Focus> {
        self.stops.last().map(|stop| self.entering(*stop, true))
    }

    fn down(&self, at: Focus) -> Option<Focus> {
        let leaving = match at {
            Focus::Tile(index, tile) => {
                let count = self.tiles(index);
                if tile / GRID_COLUMNS < count.saturating_sub(1) / GRID_COLUMNS {
                    return Some(Focus::Tile(index, (tile + GRID_COLUMNS).min(count - 1)));
                }
                Focus::Tile(index, count - 1)
            }
            Focus::Away | Focus::Root => return self.first(),
            at => at,
        };
        let count = self.stops.len();
        let next = self.position(leaving).map_or(0, |at| (at + 1) % count);
        self.stops.get(next).copied()
    }

    fn up(&self, at: Focus) -> Option<Focus> {
        let leaving = match at {
            Focus::Tile(index, tile) => {
                if tile >= GRID_COLUMNS {
                    return Some(Focus::Tile(index, tile - GRID_COLUMNS));
                }
                Focus::Tile(index, 0)
            }
            Focus::Away | Focus::Root => return self.last(),
            at => at,
        };
        let count = self.stops.len();
        let previous = self
            .position(leaving)
            .map_or(count.saturating_sub(1), |at| (at + count - 1) % count);
        let stop = self.stops.get(previous).copied()?;
        Some(self.entering(stop, true))
    }

    fn sideways(&self, at: Focus, forward: bool) -> Option<Focus> {
        let Focus::Tile(index, tile) = at else {
            return None;
        };
        let count = self.tiles(index);
        let column = tile % GRID_COLUMNS;
        match forward {
            true if column + 1 < GRID_COLUMNS && tile + 1 < count => {
                Some(Focus::Tile(index, tile + 1))
            }
            false if column > 0 => Some(Focus::Tile(index, tile - 1)),
            _ => Some(at),
        }
    }
}

fn first_focus(state: MenuContentRoot, focus_first: bool) -> Focus {
    if !focus_first {
        return Focus::Root;
    }
    let items = state.items.with(|items| items.get_untracked());
    let checked = items
        .iter()
        .position(|item| item.is_row() && item.checked.get_untracked() == Some(true));
    if let Some(index) = checked {
        return Focus::Row(index);
    }
    let stops = Stops::of(state);
    stops
        .stops
        .iter()
        .find(|stop| **stop != Focus::Back)
        .or(stops.stops.first())
        .copied()
        .unwrap_or(Focus::Root)
}

fn item_at(state: MenuContentRoot, index: usize) -> Option<Rc<MenuItem>> {
    state
        .rows
        .value()
        .borrow()
        .get(index)
        .map(|row| row.item.clone())
}

fn parent_row(state: MenuContentRoot, index: usize, depth: usize) -> Option<usize> {
    let rows = state.rows.value();
    let rows = rows.borrow();
    (0..index).rev().find(|above| {
        let item = &rows[*above].item;
        item.is_row()
            && item
                .depth
                .get_untracked()
                .is_some_and(|other| other < depth)
    })
}

fn right(state: MenuContentRoot, at: Focus, stops: &Stops) -> Option<Focus> {
    let Focus::Row(index) = at else {
        return stops.sideways(at, true);
    };
    let item = item_at(state, index)?;
    if item.opens() {
        open_submenu(state, index);
        return None;
    }
    match item.expanded.get_untracked() {
        Some(false) => {
            item.expanded.set(Some(true));
            None
        }
        Some(true) => {
            let depth = item.depth.get_untracked().unwrap_or_default();
            let next = item_at(state, index + 1)?;
            let deeper = next.depth.get_untracked().is_some_and(|next| next > depth);
            deeper.then_some(Focus::Row(index + 1))
        }
        None => None,
    }
}

fn left(state: MenuContentRoot, at: Focus, stops: &Stops) -> Option<Focus> {
    if let Focus::Tile(..) = at {
        return stops.sideways(at, false);
    }
    if let Focus::Row(index) = at
        && let Some(item) = item_at(state, index)
    {
        if item.expanded.get_untracked() == Some(true) {
            item.expanded.set(Some(false));
            return None;
        }
        let depth = item.depth.get_untracked().unwrap_or_default();
        if let Some(parent) = parent_row(state, index, depth).filter(|_| depth > 0) {
            return Some(Focus::Row(parent));
        }
    }
    state.leave();
    None
}

fn turns(state: MenuContentRoot, at: Focus, forward: bool) -> bool {
    match at {
        Focus::Tile(..) => true,
        Focus::Row(index) => item_at(state, index).is_some_and(|item| match forward {
            true => item.opens() || item.expanded.get_untracked().is_some(),
            false => {
                item.expanded.get_untracked() == Some(true)
                    || item.depth.get_untracked().is_some_and(|depth| depth > 0)
                    || state.parent.is_some()
            }
        }),
        _ => !forward && state.parent.is_some(),
    }
}

fn key(state: MenuContentRoot, at: Focus, press: KeyPress) -> bool {
    if press.modifiers.ctrl || press.modifiers.alt {
        return false;
    }
    let stops = Stops::of(state);
    let handled = match press.key {
        Key::ArrowUp | Key::ArrowDown | Key::Home | Key::End => !stops.stops.is_empty(),
        Key::ArrowRight => turns(state, at, true),
        Key::ArrowLeft => turns(state, at, false),
        Key::Escape => state.parent.is_some(),
        _ => false,
    };
    if !handled {
        return false;
    }
    if !press.pressed {
        return true;
    }
    let back = matches!(press.key, Key::ArrowLeft | Key::Escape);
    if state.page_leaves() && !back {
        return true;
    }
    let target = match press.key {
        Key::ArrowDown => stops.down(at),
        Key::ArrowUp => stops.up(at),
        Key::Home => stops.first(),
        Key::End => stops.last(),
        Key::ArrowRight => right(state, at, &stops),
        Key::ArrowLeft => left(state, at, &stops),
        _ => {
            state.leave();
            None
        }
    };
    if let Some(target) = target {
        cancel_intent(state);
        focus_on(state, target);
    }
    true
}

fn typeahead(state: MenuContentRoot, at: Focus, text: &str) {
    if state.page_leaves() {
        return;
    }
    let stops = Stops::of(state);
    let count = stops.stops.len();
    let from = stops.position(at).unwrap_or(count.saturating_sub(1));
    let matched = state
        .typeahead
        .value()
        .borrow_mut()
        .matched(text, from, count, |stop| {
            stop_label(state, stops.stops[stop])
        });
    if let Some(matched) = matched {
        cancel_intent(state);
        focus_on(state, stops.stops[matched]);
    }
}

/// What typeahead matches an item by: its label, or nothing for a disabled item
/// or the back row.
fn stop_label(state: MenuContentRoot, stop: Focus) -> String {
    let item = match stop {
        Focus::Row(index) => item_at(state, index),
        Focus::Tile(index, tile) => {
            item_at(state, index).and_then(|grid| grid.children.get_untracked().get(tile).cloned())
        }
        _ => None,
    };
    item.filter(|item| !item.disabled.get_untracked())
        .map(|item| item.label.get_untracked())
        .unwrap_or_default()
}

#[component]
pub fn MenuNodes(
    nodes: Prop<Vec<MenuNode>>,
    #[prop(default = String::new())] test_prefix: String,
) -> DynamicSegment<MenuItem> {
    let nodes = nodes.memo();
    let keys = create_memo(move || {
        nodes.with(|nodes| nodes.iter().filter_map(MenuNode::key).collect::<Vec<u64>>())
    });
    view! {
        <ForEach value={keys}>|key: u64|
            <MenuNodeItem nodes={nodes} key test_prefix={test_prefix.clone()} />
        </ForEach>
    }
}

#[component]
fn MenuNodeItem(nodes: Memo<Vec<MenuNode>>, key: u64, test_prefix: String) -> MenuItem {
    let node =
        nodes.with_untracked(|nodes| nodes.iter().find(|node| node.key() == Some(key)).cloned());
    let separated = create_memo(move || {
        nodes.with(|nodes| {
            let at = nodes.iter().position(|node| node.key() == Some(key));
            at.is_some_and(|at| at > 0 && matches!(nodes[at - 1], MenuNode::Separator))
        })
    });
    let row_test_id = node
        .as_ref()
        .and_then(MenuNode::id)
        .filter(|_| !test_prefix.is_empty())
        .map(|id| Prop::Static(format!("{test_prefix}.{id}")));
    let mut item = match node {
        Some(MenuNode::Action { action, label }) => {
            let label = label.unwrap_or_default();
            let danger = action.is_danger();
            view! {
                <MenuItem action label danger separated />
            }
        }
        Some(MenuNode::Submenu(submenu)) => {
            let items = submenu.items.clone();
            let choices = radio_choices(&items);
            let radio = submenu.glyph.is_none() && !choices.is_empty();
            let checked =
                create_memo(move || radio.then(|| choices.iter().any(|chosen| chosen.get())));
            view! {
                <MenuItem
                    label={submenu.label.clone()}
                    glyph={submenu.glyph}
                    checked
                    radio
                    separated
                >
                    <MenuNodes nodes={items} test_prefix />
                </MenuItem>
            }
        }
        Some(MenuNode::Separator) | None => view! {
            <MenuItem label="" disabled=true />
        },
    };
    item.test_id = row_test_id;
    item
}

fn radio_choices(nodes: &[MenuNode]) -> Vec<Prop<bool>> {
    nodes
        .iter()
        .flat_map(|node| match node {
            MenuNode::Action { action, .. } if action.is_radio() => {
                action.checked().into_iter().collect()
            }
            MenuNode::Submenu(submenu) => radio_choices(&submenu.items),
            MenuNode::Action { .. } | MenuNode::Separator => Vec::new(),
        })
        .collect()
}

#[derive(Clone, Copy)]
pub struct MenuContentApi(MenuContentRoot);

impl MenuContentApi {
    pub fn row_count(&self) -> usize {
        self.0.rows.value().borrow().len()
    }

    pub fn row_button(&self, index: usize) -> NodeId {
        self.0.rows.value().borrow()[index].button.get()
    }

    pub fn tile_button(&self, index: usize, tile: usize) -> NodeId {
        let rows = self.0.rows.value();
        let rows = rows.borrow();
        let button = rows[index].tiles.value().borrow()[tile].button;
        button.get()
    }

    pub fn page(&self) -> Option<NodeId> {
        let state = &self.0;
        state.page.get_untracked()?;
        state.page_content.try_get()
    }

    pub fn row_submenu_content(&self, index: usize) -> Option<NodeId> {
        self.0.rows.value().borrow()[index]
            .submenu
            .content
            .try_get()
    }

    pub fn root_focusable(&self) -> NodeId {
        self.0.root.get()
    }
}
