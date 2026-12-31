use be_lib_stable_hash::HashMap;
use std::cell::Cell;
use std::rc::Rc;

use beui_components_unstyled::actions::{Action, MenuNode};
use beui_components_unstyled::provide_covers;
use beui_dock_state::{DockAlign, DockBarPlacement, DockEdge, LeafId, TabId};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::window::{WindowEdge, WindowId};
use beui_view::types::{Direction, HostTransform, PointerPress, Pos2, Rect, Vec2};

use crate::DockMode;
use crate::link::{DockBarMove, DockDragStage, DockHosted, DockRequest};

pub trait DockTabDriver {
    fn shown(&self, tab: TabId) -> bool;
    fn handle(&self, tab: TabId) -> Option<NodeId>;
    fn covers(&self, tab: TabId) -> Vec<Rect>;
    fn fullscreen(&self, tab: TabId) -> bool;
    fn enter_fullscreen(&self, tab: TabId);
    fn leave_fullscreen(&self, tab: TabId);
    fn focused(&self, tab: TabId) -> bool;
    fn attention(&self, tab: TabId) -> Option<u64>;
    fn show(&self, tab: TabId);
    fn content_focused(&self, tab: TabId);
    fn window_size(&self, tab: TabId) -> Option<Vec2>;
    fn resize_window(&self, tab: TabId, size: Vec2);
    fn carry_window(&self, tab: TabId, edge: Option<WindowEdge>);
    fn open_menu(&self, tab: TabId, at: Pos2);
    fn hide_window(&self, tab: TabId);
    fn brought_forward(&self, tab: TabId) -> Option<u64>;
    fn keyboard(&self, tab: TabId) -> Option<u64>;
    fn take_keyboard(&self, tab: TabId);
}

#[derive(Clone, Copy)]
pub struct DockTabControl {
    tab: TabId,
    backing: Backing,
}

#[derive(Clone, Copy)]
enum Backing {
    Local(Stored<Rc<dyn DockTabDriver>>),
    Hosted {
        hosted: Memo<Option<DockHosted>>,
        request: Callback<DockRequest>,
        claimed: StoredCell<bool>,
    },
}

impl DockTabControl {
    pub fn local(tab: TabId, driver: Rc<dyn DockTabDriver>) -> Self {
        Self {
            tab,
            backing: Backing::Local(store(driver)),
        }
    }

    pub fn hosted(
        tab: TabId,
        hosted: Memo<Option<DockHosted>>,
        request: Callback<DockRequest>,
    ) -> Self {
        Self {
            tab,
            backing: Backing::Hosted {
                hosted,
                request,
                claimed: StoredCell::new(false),
            },
        }
    }

    pub fn is_hosted(&self) -> bool {
        matches!(self.backing, Backing::Hosted { .. })
    }

    /// Lets one child in a hosted body claim the tab; later callers get false.
    pub fn claim_body(&self) -> bool {
        let Backing::Hosted { claimed, .. } = self.backing else {
            return false;
        };
        if claimed.replace(true) {
            return false;
        }
        on_cleanup(move || {
            claimed.set(false);
        });
        true
    }

    fn driver(&self) -> Option<Rc<dyn DockTabDriver>> {
        match self.backing {
            Backing::Local(driver) => driver.try_value().map(|driver| Rc::clone(&*driver)),
            Backing::Hosted { .. } => None,
        }
    }

    fn read_hosted<R>(&self, read: impl FnOnce(&DockHosted) -> R) -> Option<R> {
        match self.backing {
            Backing::Hosted { hosted, .. } => hosted.with(|hosted| hosted.as_ref().map(read)),
            Backing::Local(_) => None,
        }
    }

    fn ask(&self, request: DockRequest) {
        if let Backing::Hosted { request: send, .. } = self.backing {
            send.call(request);
        }
    }

    /// Has what is built from here on be in the tab: `use_dock_tab` answers it, and a `PanZoom`
    /// fits its world in what the dock's bars leave clear.
    pub fn provide(self) {
        provide_context(self);
        provide_covers(create_memo(move || self.covers()));
    }

    pub fn tab(&self) -> TabId {
        self.tab
    }

    /// What lies over the tab, its bars and those of what holds it, in the points of its body.
    fn covers(&self) -> Vec<Rect> {
        self.read_hosted(|hosted| hosted.covers_of(self.tab))
            .or_else(|| Some(self.driver()?.covers(self.tab)))
            .unwrap_or_default()
    }

    pub fn handle(&self) -> Option<NodeId> {
        self.driver()?.handle(self.tab)
    }

    /// Whether the dock shows its content, focused or not.
    pub fn shown(&self) -> bool {
        self.read_hosted(|hosted| hosted.visible.contains(&self.tab))
            .or_else(|| Some(self.driver()?.shown(self.tab)))
            .unwrap_or(false)
    }

    pub fn anchor(&self) -> Option<Rect> {
        if self.fullscreen() {
            return None;
        }
        follow_window_rect(self.handle()?)
    }

    pub fn fullscreen(&self) -> bool {
        if let Some(fullscreen) = self.read_hosted(|hosted| hosted.fullscreen == Some(self.tab)) {
            return fullscreen;
        }
        self.driver()
            .is_some_and(|driver| driver.fullscreen(self.tab))
    }

    pub fn enter_fullscreen(&self) {
        self.ask(DockRequest::Fullscreen(Some(self.tab)));
        if let Some(driver) = self.driver() {
            driver.enter_fullscreen(self.tab);
        }
    }

    pub fn leave_fullscreen(&self) {
        if self.is_hosted() && self.fullscreen() {
            self.ask(DockRequest::Fullscreen(None));
        }
        if let Some(driver) = self.driver() {
            driver.leave_fullscreen(self.tab);
        }
    }

    pub fn focused(&self) -> bool {
        if let Some(focused) = self.read_hosted(|hosted| hosted.focused == Some(self.tab)) {
            return focused;
        }
        self.driver().is_some_and(|driver| driver.focused(self.tab))
    }

    /// Changes each time a press on the parent's panel flashes this modal dialog, so content whose
    /// keyboard lives in another document can take it there.
    pub fn attention(&self) -> Option<u64> {
        if let Some(called) = self.read_hosted(|hosted| hosted.called) {
            return called
                .filter(|(tab, _)| *tab == self.tab)
                .map(|(_, count)| count);
        }
        self.driver()?.attention(self.tab)
    }

    pub fn show(&self) {
        self.ask(DockRequest::Show(self.tab));
        if let Some(driver) = self.driver() {
            driver.show(self.tab);
        }
    }

    /// The keyboard went into a view of the tab's content that this document's focus does not
    /// see (a child editor's): shows the tab, and lets the dock hand the keyboard on to the tab
    /// shown in its place, as it does for focus inside the panel.
    pub fn content_focused(&self) {
        self.ask(DockRequest::Show(self.tab));
        if let Some(driver) = self.driver() {
            driver.content_focused(self.tab);
        }
    }

    pub fn window_size(&self) -> Option<Vec2> {
        self.driver()?.window_size(self.tab)
    }

    /// Sizes the floating window showing this tab, never below `MIN_WINDOW_SIZE.x` wide. Where a host
    /// opens windows this becomes a `WindowRequest::Resize`.
    pub fn resize_window(&self, size: Vec2) {
        if let Some(driver) = self.driver() {
            driver.resize_window(self.tab, size);
        }
    }

    /// The press that comes next on this tab's floating window moves it, or resizes it by `edge`:
    /// its content hands on the press it holds (a program's own title bar). A docked tab ignores
    /// it.
    pub fn carry_window(&self, edge: Option<WindowEdge>) {
        if let Some(driver) = self.driver() {
            driver.carry_window(self.tab, edge);
        }
    }

    /// Opens the tab's menu at `at`, in the points of the dock's window, while its tab shows.
    pub fn open_menu(&self, at: Pos2) {
        if let Some(driver) = self.driver() {
            driver.open_menu(self.tab, at);
        }
    }

    /// Hides the floating window showing this tab, which showing the tab brings back. A docked tab
    /// ignores it, and one without `may_hide`.
    pub fn hide_window(&self) {
        if let Some(driver) = self.driver() {
            driver.hide_window(self.tab);
        }
    }

    /// Changes each time this tab's floating window comes to the front (opened, shown, switched to, or
    /// left in front by a close; not while the dock is built or restored), without moving the focus.
    pub fn brought_forward(&self) -> Option<u64> {
        self.driver()?.brought_forward(self.tab)
    }

    /// Changes each time the dock gives this tab the keyboard, so content whose keyboard lives in
    /// another document (a program's window, a child block) can ask for it there.
    pub fn keyboard(&self) -> Option<u64> {
        self.driver()?.keyboard(self.tab)
    }

    /// Has the dock give this tab the keyboard, back where it was in it.
    pub fn take_keyboard(&self) {
        if let Some(driver) = self.driver() {
            driver.take_keyboard(self.tab);
        }
    }
}

pub fn use_dock_tab() -> Option<DockTabControl> {
    use_context::<DockTabControl>()
}

/// The pane an empty pane's view stands in, as `DockTabControl` is a tab body's tab: content that
/// takes the focus in another document (a child block) focuses the pane with it, which brings the
/// pane's window in front.
#[derive(Clone, Copy)]
pub struct DockPaneControl {
    leaf: LeafId,
    focus: Callback<LeafId>,
}

impl DockPaneControl {
    pub fn new(leaf: LeafId, focus: Callback<LeafId>) -> Self {
        Self { leaf, focus }
    }

    pub fn focus(&self) {
        self.focus.call(self.leaf);
    }
}

pub fn use_dock_pane() -> Option<DockPaneControl> {
    use_context::<DockPaneControl>()
}

#[derive(Clone, Copy)]
struct ShowsThrough(Memo<bool>);

/// Makes every dock built below show through like a `see_through` tab while `shows` is true, except
/// in floating windows; be-sdk-beui's frame uses it for an editor kept to its card on its parent's
/// stage.
pub fn provide_dock_shows_through(shows: Memo<bool>) {
    provide_context(ShowsThrough(shows));
}

pub fn dock_shows_through() -> Memo<bool> {
    match use_context::<ShowsThrough>() {
        Some(ShowsThrough(shows)) => shows,
        None => create_memo(|| false),
    }
}

pub type DockMenus = HashMap<TabId, (u64, Memo<Vec<MenuNode>>)>;

#[derive(Clone, Copy)]
pub struct DockTabMenu {
    pub tab: TabId,
    pub menu: Signal<DockMenus>,
}

thread_local! {
    static NEXT_KEY: Cell<u64> = const { Cell::new(1) };
}

/// Hands the enclosing tab's menu to the dock: shown behind More, with `.pin(..)` actions moved into
/// the bar.
pub fn dock_menu(items: Memo<Vec<MenuNode>>) {
    let Some(DockTabMenu { tab, menu }) = use_context::<DockTabMenu>() else {
        return;
    };
    let key = NEXT_KEY.with(|next| next.replace(next.get() + 1));
    menu.update(|all| {
        all.insert(tab, (key, items));
    });
    on_cleanup(move || {
        menu.update(|all| {
            if all.get(&tab).is_some_and(|(held, _)| *held == key) {
                all.remove(&tab);
            }
        });
    });
}

pub fn dock_menu_items(menus: ReadSignal<DockMenus>, tab: Option<TabId>) -> Vec<MenuNode> {
    let Some(tab) = tab else {
        return Vec::new();
    };
    menus
        .with(|menus| menus.get(&tab).map(|(_, items)| *items))
        .map(|items| items.get())
        .unwrap_or_default()
}

/// The tabs and bars whose panels hold something yet to open, by what does (`dock_opening`).
pub type DockOpenings = Vec<(TabId, u64)>;

#[derive(Clone, Copy)]
pub struct DockTabOpening {
    pub tab: TabId,
    pub openings: Signal<DockOpenings>,
}

/// Tells the dock that the enclosing tab's or bar's panel holds something that opens only while it is shown (a
/// child block's editor), while `opens`: a page that back leads to is shown until it opened.
pub fn dock_opening(opens: Memo<bool>) {
    let Some(DockTabOpening { tab, openings }) = use_context::<DockTabOpening>() else {
        return;
    };
    let key = NEXT_KEY.with(|next| next.replace(next.get() + 1));
    let tell = move |opens: bool| {
        openings.update(|all| {
            all.retain(|(_, held)| *held != key);
            if opens {
                all.push((tab, key));
            }
        });
    };
    // At once: once the panel is built, what has told nothing is taken to be open.
    untrack(|| tell(opens.get()));
    create_effect_on_change(move || opens.get(), move |opens, _| tell(*opens));
    on_cleanup(move || {
        if openings.is_alive() {
            openings.update(|all| all.retain(|(_, held)| *held != key));
        }
    });
}

/// How far down each tab's panel its page starts (`dock_page_top`), by what says so.
pub type DockPageTops = HashMap<TabId, (u64, Memo<f32>)>;

#[derive(Clone, Copy)]
pub struct DockTabPageTop {
    pub tab: TabId,
    pub tops: Signal<DockPageTops>,
}

/// Tells the dock that the page in the enclosing tab's panel starts `top` below the panel's top, or
/// what covers that, as what is said of the page is above it: the bars over the page keep below it.
pub fn dock_page_top(top: Memo<f32>) {
    let Some(DockTabPageTop { tab, tops }) = use_context::<DockTabPageTop>() else {
        return;
    };
    let key = NEXT_KEY.with(|next| next.replace(next.get() + 1));
    tops.update(|all| {
        all.insert(tab, (key, top));
    });
    on_cleanup(move || {
        if tops.is_alive() {
            tops.update(|all| {
                if all.get(&tab).is_some_and(|(held, _)| *held == key) {
                    all.remove(&tab);
                }
            });
        }
    });
}

/// How the body of a bar that another draws than the dock's own document (an app) is drawn, which
/// may come later than what the dock asks of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BarDrawn {
    /// Its size is not known yet: it takes no room and shows nothing.
    Unmeasured,
    /// As it lies along this direction: put where it lies along the other, it goes there once it is
    /// drawn so.
    Along(Direction),
}

pub trait DockBarDriver {
    fn placement(&self, bar: TabId) -> Option<DockBarPlacement>;
    /// Whether the page `bar` belongs to runs on beneath a bar beside it (`DockBarControl::over_stacked`).
    fn runs_beneath(&self, bar: TabId) -> bool;
    /// The display one of the dock's own bars is on.
    fn display(&self, bar: TabId) -> Option<u32>;
    fn is_hidden(&self, bar: TabId) -> bool;
    fn set_hidden(&self, bar: TabId, hidden: bool);
    fn moving(&self, bar: TabId) -> bool;
    fn place(&self, bar: TabId, placement: DockBarPlacement);
    fn pop_out(&self, bar: TabId);
    /// `bar`'s body, which another draws, is `drawn` so now, or as the dock asks of it (none).
    fn body_drawn(&self, bar: TabId, drawn: Option<BarDrawn>);
    /// What the grip's `Interactive` lifts once a press on it (`down`, where it went down)
    /// passes the threshold, or a key lifts it: `None` when its window moves itself instead.
    fn carry(&self, bar: TabId, down: PointerPress) -> Option<beui_view::drag::Carry>;
}

#[derive(Clone, Copy)]
pub struct DockBarControl {
    bar: TabId,
    backing: BarBacking,
    /// Where it is until what holds it says.
    declared: DockBarPlacement,
    menu: Memo<Vec<MenuNode>>,
    surface: NodeRef,
}

#[derive(Clone, Copy)]
enum BarBacking {
    Local(Stored<Rc<dyn DockBarDriver>>),
    Hosted {
        hosted: Memo<Option<DockHosted>>,
        request: Callback<DockRequest>,
        last: Signal<Option<Carry>>,
    },
    /// A local bar its dock lends a host (`DockHost`'s `bars`): hosted while the host holds
    /// it, local otherwise, one panel either way.
    Joined {
        local: Stored<Rc<dyn DockBarDriver>>,
        hosted: Memo<Option<DockHosted>>,
        request: Callback<DockRequest>,
        last: Signal<Option<Carry>>,
    },
}

/// How a bar is backed now (`DockBarControl::backing`).
#[derive(Clone, Copy)]
enum Backed {
    Local(Stored<Rc<dyn DockBarDriver>>),
    Hosted {
        hosted: Memo<Option<DockHosted>>,
        request: Callback<DockRequest>,
        last: Signal<Option<Carry>>,
    },
}

#[derive(Clone, Copy, PartialEq)]
struct Carry {
    home: WindowId,
    start: Option<HostTransform>,
    at: Pos2,
}

/// Where a bar is whose dock says no place for it.
const UNPLACED: DockBarPlacement = DockBarPlacement::Over(DockEdge::Top, DockAlign::Center);

impl DockBarControl {
    pub fn local(bar: TabId, driver: Rc<dyn DockBarDriver>, menu: Memo<Vec<MenuNode>>) -> Self {
        Self {
            bar,
            backing: BarBacking::Local(store(driver)),
            declared: UNPLACED,
            menu,
            surface: NodeRef::new(),
        }
    }

    /// A bar a host shows, `declared` where its editor declared it, which it is until the host
    /// says.
    pub fn hosted(
        bar: TabId,
        declared: DockBarPlacement,
        hosted: Memo<Option<DockHosted>>,
        request: Callback<DockRequest>,
    ) -> Self {
        let placement =
            create_memo(move || hosted.with(|hosted| hosted.as_ref()?.state.bar_placement(bar)));
        let place = Callback::new(move |placement: Option<DockBarPlacement>| {
            request.call(DockRequest::PlaceBar(bar, placement));
        });
        let hide = Callback::new(move |()| request.call(DockRequest::HideBar(bar, true)));
        Self {
            bar,
            backing: BarBacking::Hosted {
                hosted,
                request,
                last: create_signal(None),
            },
            declared,
            menu: bar_menu(placement, place, hide, None),
            surface: NodeRef::new(),
        }
    }

    /// A local bar its dock lends a host through `request`, whose answers are `hosted`: its
    /// panel, built once, shows in the dock or the host, and goes to whichever holds it now.
    /// Its `menu` is the local one, whose choices its dock forwards while the host holds it.
    pub fn joined(
        bar: TabId,
        driver: Rc<dyn DockBarDriver>,
        menu: Memo<Vec<MenuNode>>,
        hosted: Memo<Option<DockHosted>>,
        request: Callback<DockRequest>,
    ) -> Self {
        Self {
            bar,
            backing: BarBacking::Joined {
                local: store(driver),
                hosted,
                request,
                last: create_signal(None),
            },
            declared: UNPLACED,
            menu,
            surface: NodeRef::new(),
        }
    }

    /// How it is backed now: a joined bar is hosted while its host holds it.
    fn backing(&self) -> Backed {
        match self.backing {
            BarBacking::Local(driver) => Backed::Local(driver),
            BarBacking::Hosted {
                hosted,
                request,
                last,
            } => Backed::Hosted {
                hosted,
                request,
                last,
            },
            BarBacking::Joined {
                local,
                hosted,
                request,
                last,
            } => match hosted.with(Option::is_some) {
                true => Backed::Hosted {
                    hosted,
                    request,
                    last,
                },
                false => Backed::Local(local),
            },
        }
    }

    fn driver(&self) -> Option<Rc<dyn DockBarDriver>> {
        match self.backing() {
            Backed::Local(driver) => driver.try_value().map(|driver| Rc::clone(&*driver)),
            Backed::Hosted { .. } => None,
        }
    }

    pub fn bar(&self) -> TabId {
        self.bar
    }

    pub fn surface(&self) -> NodeRef {
        self.surface
    }

    pub fn is_hosted(&self) -> bool {
        matches!(self.backing(), Backed::Hosted { .. })
    }

    pub fn placement(&self) -> DockBarPlacement {
        let bar = self.bar;
        let placement = match self.backing() {
            Backed::Local(_) => self.driver().and_then(|driver| driver.placement(bar)),
            Backed::Hosted { hosted, .. } => {
                hosted.with(|hosted| hosted.as_ref()?.bar_placement(bar))
            }
        };
        placement.unwrap_or(self.declared)
    }

    /// Says how its body is drawn now, where the dock's own document does not draw it; none, as at
    /// first, for as the dock asks of it.
    pub fn body_drawn(&self, drawn: Option<BarDrawn>) {
        if let Some(driver) = self.driver() {
            driver.body_drawn(self.bar, drawn);
        }
    }

    /// Whether it floats over its page, as one beside its tab does too where the dock shows one tab
    /// at a time.
    pub fn floats(&self) -> bool {
        !self.placement().is_beside() || self.over_stacked()
    }

    /// Whether it is a tab's of a dock that shows one tab at a time, as on a phone, and so floats
    /// over that tab's page wherever it is.
    pub fn over_stacked(&self) -> bool {
        let bar = self.bar;
        match self.backing() {
            Backed::Local(_) => self.driver().is_some_and(|driver| driver.runs_beneath(bar)),
            Backed::Hosted { hosted, .. } => hosted.with(|hosted| {
                hosted.as_ref().is_some_and(|hosted| {
                    hosted.mode == DockMode::Stacked && hosted.bar_display(bar).is_none()
                })
            }),
        }
    }

    /// The display one of the dock's own bars is on; `None` while it is on none there, and for a
    /// tab's.
    pub fn display(&self) -> Option<u32> {
        let bar = self.bar;
        match self.backing() {
            Backed::Local(_) => self.driver()?.display(bar),
            Backed::Hosted { hosted, .. } => {
                hosted.with(|hosted| hosted.as_ref()?.bar_display(bar))
            }
        }
    }

    pub fn edge(&self) -> DockEdge {
        self.placement().edge()
    }

    pub fn is_hidden(&self) -> bool {
        let bar = self.bar;
        match self.backing() {
            Backed::Local(_) => self.driver().is_some_and(|driver| driver.is_hidden(bar)),
            Backed::Hosted { hosted, .. } => hosted.with(|hosted| {
                hosted
                    .as_ref()
                    .is_some_and(|hosted| hosted.state.is_bar_hidden(bar))
            }),
        }
    }

    pub fn hide(&self) {
        self.set_hidden(true);
    }

    pub fn show(&self) {
        self.set_hidden(false);
    }

    fn set_hidden(&self, hidden: bool) {
        match self.backing() {
            Backed::Local(_) => {
                if let Some(driver) = self.driver() {
                    driver.set_hidden(self.bar, hidden);
                }
            }
            Backed::Hosted { request, .. } => {
                request.call(DockRequest::HideBar(self.bar, hidden));
            }
        }
    }

    /// The direction it is laid out along: its place's, but for a while as that turns
    /// (`DockHosted::unturned`).
    pub fn direction(&self) -> Direction {
        let hosted = match self.backing() {
            Backed::Local(_) => None,
            Backed::Hosted { hosted, .. } => {
                hosted.with(|hosted| hosted.as_ref()?.bar_direction(self.bar))
            }
        };
        hosted.unwrap_or_else(|| self.placement().direction())
    }

    pub fn menu(&self) -> Memo<Vec<MenuNode>> {
        self.menu
    }

    pub fn moving(&self) -> bool {
        match self.backing() {
            Backed::Local(_) => self.driver().is_some_and(|driver| driver.moving(self.bar)),
            Backed::Hosted { last, .. } => last.with(Option::is_some),
        }
    }

    pub fn place(&self, placement: DockBarPlacement) {
        match self.backing() {
            Backed::Local(_) => {
                if let Some(driver) = self.driver() {
                    driver.place(self.bar, placement);
                }
            }
            Backed::Hosted { request, .. } => {
                request.call(DockRequest::PlaceBar(self.bar, Some(placement)));
            }
        }
    }

    pub fn pop_out(&self) {
        match self.backing() {
            Backed::Local(_) => {
                if let Some(driver) = self.driver() {
                    driver.pop_out(self.bar);
                }
            }
            Backed::Hosted { request, .. } => {
                request.call(DockRequest::PlaceBar(self.bar, None));
            }
        }
    }

    /// What a local bar's grip lifts onto the drag board once a press passes the threshold
    /// (`down` is where it went down), or a key lifts it; `None` for a hosted bar, whose
    /// moves go to its root as `begin_move` sends them, or a local one whose window moves
    /// itself.
    pub fn carry(&self, down: PointerPress) -> Option<beui_view::drag::Carry> {
        self.driver()?.carry(self.bar, down)
    }

    /// Called from a handle's `on_drag` once past the drag threshold and `carry` declined, with
    /// the press that went down, then with each move; a local control ignores it. A hosted control turns it into `DockRequest::MoveBar`, mapping the press back
    /// into the body's window with `window_point` when the pointer is over another window of the program.
    pub fn begin_move(&self, press: PointerPress) {
        let Backed::Hosted { request, last, .. } = self.backing() else {
            return;
        };
        let carried = last.get_untracked();
        let home = carried.map_or(press.window, |carry| carry.home);
        let start = carried.map_or_else(|| to_host(home), |carry| carry.start);
        let Some(at) = window_point(press.pos, press.window, home) else {
            return;
        };
        let at = match (start, to_host(home)) {
            (Some(start), Some(now)) => start.inverse_point(now.point(at)),
            _ => at,
        };
        last.set(Some(Carry { home, start, at }));
        request.call(DockRequest::MoveBar(
            self.bar,
            DockBarMove {
                at,
                stage: DockDragStage::Move,
            },
        ));
    }

    /// Drops a bar a hosted control is carrying, or puts it back where it was if the drag was
    /// `cancelled`; a local control ignores it.
    pub fn end_move(&self, cancelled: bool) {
        let Backed::Hosted { request, last, .. } = self.backing() else {
            return;
        };
        let Some(Carry { at, .. }) = last.get_untracked() else {
            return;
        };
        last.set(None);
        request.call(DockRequest::MoveBar(
            self.bar,
            DockBarMove {
                at,
                stage: match cancelled {
                    true => DockDragStage::Cancel,
                    false => DockDragStage::Drop,
                },
            },
        ));
    }
}

pub fn use_dock_bar() -> Option<DockBarControl> {
    use_context::<DockBarControl>()
}

/// The grip menu's "Auto-hide": shown while `offered`, checked while `on`.
#[derive(Clone, Copy)]
pub struct BarAutoHide {
    pub offered: Memo<bool>,
    pub on: Memo<bool>,
    pub set: Callback<bool>,
}

pub fn bar_menu(
    placement: Memo<Option<DockBarPlacement>>,
    place: Callback<Option<DockBarPlacement>>,
    hide: Callback<()>,
    auto_hide: Option<BarAutoHide>,
) -> Memo<Vec<MenuNode>> {
    let item = move |target: DockBarPlacement, label: String| {
        let id = format!("dock.bar.{}", target.name());
        let chosen = create_memo(move || {
            placement
                .get()
                .is_some_and(|placement| placement.same_place(target))
        });
        let action = Action::new(id, label, move || match target {
            DockBarPlacement::Window { .. } => place.call(None),
            target => place.call(Some(target)),
        })
        .radio(chosen)
        .detached();
        MenuNode::action(&action)
    };
    let mut nodes = Vec::new();
    let groups: [(
        fn(DockEdge, DockAlign) -> DockBarPlacement,
        &str,
        &str,
        &str,
        &str,
    ); 2] = [
        (
            DockBarPlacement::Over,
            "Float over the",
            "Over the",
            "dock.bar.over.ends",
            "Float at an end of an edge",
        ),
        (
            DockBarPlacement::Beside,
            "Dock along the",
            "Along the",
            "dock.bar.beside.ends",
            "Dock at an end of an edge",
        ),
    ];
    for (placed, centred, at_end, ends_id, ends_label) in groups {
        let mut ends = Vec::new();
        for edge in DockEdge::ALL {
            nodes.push(item(
                placed(edge, DockAlign::Center),
                format!("{centred} {}", edge.name()),
            ));
            for align in [DockAlign::Start, DockAlign::End] {
                if let Some(side) = align.side(edge) {
                    let label = format!("{at_end} {}, at the {side}", edge.name());
                    ends.push(item(placed(edge, align), label));
                }
            }
        }
        nodes.push(MenuNode::submenu(ends_id, ends_label, None, ends));
        nodes.push(MenuNode::Separator);
    }
    nodes.push(item(
        DockBarPlacement::Window {
            edge: DockEdge::Top,
            origin: Pos2::ZERO,
        },
        "Pop out into a window".to_owned(),
    ));
    nodes.push(MenuNode::Separator);
    let auto_hidden = auto_hide.map(|auto_hide| {
        let action = Action::new("dock.bar.auto-hide", "Auto-hide", move || {
            auto_hide.set.call(!untrack(|| auto_hide.on.get()))
        })
        .checked(auto_hide.on)
        .detached();
        (auto_hide.offered, MenuNode::action(&action))
    });
    let hidden = Action::new("dock.bar.hide", "Hide", move || hide.call(())).detached();
    nodes.push(MenuNode::action(&hidden));
    create_memo(move || {
        let mut shown = nodes.clone();
        if let Some((offered, item)) = &auto_hidden
            && offered.get()
        {
            shown.insert(shown.len() - 1, item.clone());
        }
        shown
    })
}
