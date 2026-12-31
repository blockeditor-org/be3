use beui_components_unstyled::LayerPolicy;
use beui_components_unstyled::{Action, Chord, MenuNode, tidy_menu};
use beui_view::types::icons::Glyph;
mod arriving;
mod bars;
mod beside;
mod compact;
mod dialog;
mod fluid;
mod fullscreen;
mod halves;
mod hosting;
mod keyboard;
mod landing;
mod leaving;
mod modifier_drag;
mod patience;
mod reveal;
mod switch;
mod tab_menu;
#[cfg(test)]
mod tests;

use be_lib_stable_hash::{HashMap, HashSet};
use beui_view::types::AboveEmbeds;
use keyboard::Awaiting;
use landing::Landing;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use accesskit::{Node, Role};

use be_lib_motion::Spring;
use be_lib_motion::rubber_band::Band;
use beui_components_unstyled::Choice;
use beui_components_unstyled::ChoiceKind;
use beui_components_unstyled::ChoiceOption;
use beui_components_unstyled::ChoiceOptionHandle;
use beui_components_unstyled::DragPoint;
use beui_components_unstyled::NameEnd;
use beui_components_unstyled::PopupHandle;
use beui_components_unstyled::Window;
use beui_components_unstyled::back_slide::{
    BackSlide, BackSlideApi, Beside, MovesTo, PageMove, Unpressable,
};
use beui_components_unstyled::context_menu::ContextMenu;
use beui_components_unstyled::drawn_child;
use beui_components_unstyled::glide::GlideApi;
use beui_components_unstyled::menu::{MenuItem, MenuNodes};
use beui_components_unstyled::menu_popup::MenuPopup;
use beui_components_unstyled::steps_back;
use beui_components_unstyled::{
    Glide, Reorder, ReorderEntry, ReorderEntryHandle, ReorderHandle, ReorderMove, carrying,
    drag_board, use_drop_site,
};
use beui_components_unstyled::{Scroll, ScrollHandle, ScrollViewport};
use beui_view::components::root::Root;
use beui_view::drag::{Carry, CarryScrolls};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::OverlayAnchor;
use beui_view::reactive::*;
use beui_view::types::Color;
use beui_view::types::DragGesture;
use beui_view::types::Image;
use beui_view::types::KeyPhase;
use beui_view::types::Placement;
use beui_view::types::ScrollPosition;
use beui_view::types::pixel_grid::PixelGrid;
use beui_view::types::window::{
    HostPlacement, WindowEdge, WindowId, WindowPlacement, WindowReport,
};
use beui_view::types::{Align, Align2, InsetSides, Pos2, Rect, Sides, Vec2, pos2, vec2};
use beui_view::types::{Area, Claim, FingerClaim, HitRegion};
use beui_view::types::{CanvasArrangement, Direction};
use beui_view::types::{
    CursorIcon, Key, KeyPress, Modifiers, PointerButton, PointerInput, PointerPress, PointerStage,
};
use beui_view::window::{WindowHandle, opens_windows, provide_window, use_window, window_origin};

use arriving::{Arriving, arriving};
pub(crate) use bars::BarCovers;
pub use bars::DockBarBandHandle;
use bars::{
    BarHolder, BarPanels, DockBarLifted, DockBarWindows, DockBarred, DockDisplayBars, Lifting,
};
pub use beside::DockBesideHandle;
use compact::DockCompactView;
use dialog::{DialogParts, DockDialogs};
pub use dialog::{DockDialogHandle, DockDialogSheetHandle};
use fullscreen::DockAway;
pub use fullscreen::DockAwayHandle;
pub(crate) use halves::{DockCardCarry, DockCarriedCard};
use halves::{DockHalfOpened, DockHalvesView};
use hosting::holding_area;
use hosting::manager::{floating_surface, hide_floating};
pub use hosting::{DockArea, DockDisplay, DockHost, DockHostLayout, DockWindowActions};
use leaving::DockPage;
use modifier_drag::{Resized, modifier_resize};
pub use reveal::HiddenBand;
pub use switch::DockSwitchHandle;
use switch::DockSwitchView;
use tab_menu::{AskedTabMenu, TabItems};

use beui_dock::{
    DockDeclaredClosed, DockDeclaredLifted, DockMenus, DockOpenings, DockPageTops, DockPaneControl,
    DockPathPlace, DockRequest, DockTabControl, DockTabDriver, DockTabMenu, DockTabOpening,
    DockTabPageTop, dock_menu_items,
};
use beui_dock_state::*;

const EDGE_ZONE: f32 = 0.22;
/// How far past its strip's edge a tab still counts as in sight, for places that are rounded.
const SIGHT_SLACK: f32 = 0.5;
/// A floating window's resize grips lie wholly outside its rect in a ring this wide, so neither the
/// grips nor the splitters (which take presses only in the gap they draw) reach over content.
pub const HANDLE_REACH: f32 = 8.0;
/// How far past its edges what a floating window is drawn with may go: a line around it.
const LINE_REACH: f32 = 1.0;
/// How far each corner's grip runs along both edges.
const GRIP_CORNER: f32 = 24.0;
const SPLIT_STEP: f32 = 0.02;
const SIDEBAR_STEP: f32 = 16.0;
const SIDEBAR_SECONDS: f32 = 0.18;
/// How long the menu of a page that is whole only at rest takes to come into its bar.
const MENU_SECONDS: f32 = 0.18;
const FLOAT_INSET: Vec2 = Vec2::new(64.0, 48.0);
const GRAB_OFFSET: Vec2 = Vec2::new(72.0, 14.0);
/// How deep the places beside all tabs reach into a page that has places of its own, and how deep
/// one is held once reached.
const OUTER_EDGE: f32 = 24.0;
const OUTER_EDGE_HELD: f32 = 48.0;
/// How many of its documents a tab shows the icons of.
const TAB_ICONS: usize = 3;
const WINDOW_KEEP_VISIBLE: f32 = 96.0;

/// The dock as it is after a drop, while one is about to be made.
type After = Memo<Option<Rc<DockState>>>;

pub struct DockTabHandle {
    pub entry: Entry,
    pub leaf: LeafId,
    pub floating: bool,
    pub pinned: bool,
    pub vertical: bool,
    pub icons_only: Memo<bool>,
    pub title: Memo<String>,
    /// The icons of its documents, up to three, the one shown last first.
    pub icons: Memo<Vec<Glyph>>,
    pub picture: Memo<Option<Image>>,
    /// An unread count the tab shows beside its title as a badge; zero shows none.
    pub unread: Memo<u32>,
    /// What marks the tab beside its title.
    /// What stands before its title, in a row of tabs.
    pub path: Option<DockPathHandle>,
    pub tabs: Memo<Vec<TabId>>,
    pub has_next: Memo<bool>,
    pub selected: Memo<bool>,
    /// Whether its pane is the focused one, which its shown tab alone says.
    pub pane_focused: Memo<bool>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
    /// Whether what is carried would go into it.
    pub takes: Memo<bool>,
    pub dragged: Memo<bool>,
    pub closable: Memo<bool>,
    pub waiting: Memo<bool>,
    pub test_key: Memo<Option<String>>,
    pub notice: Memo<Option<String>>,
    pub close: Callback<()>,
    /// What `close` closes: "Close tab", or "Close document" inside a tab of several.
    pub close_label: &'static str,
    /// Whether its name is edited in it, which then places a `NameField` that ends in `on_named`.
    pub naming: Memo<bool>,
    pub on_named: Callback<NameEnd>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DockDragged {
    Entry(Entry),
    /// A tab an editor drags out of itself, over what the panes show: one the dock has, or that it asks
    /// for once that is dropped (`DockHostLayout::carry_lifted`).
    Lifted(Entry),
    Pane(LeafId),
    Bar(TabId),
}

/// What a dock's carry holds: the tab or pane dragged, named with the dock it is from (its
/// `State::id`), so another dock whose tab ids coincide neither takes it nor hides a tab of its
/// own for it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DockCarry {
    dock: u64,
    dragged: DockDragged,
}

/// A splitter carried on the board, named with its dock (`State::id`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct SplitterCarry {
    dock: u64,
    split: SplitId,
}

/// What a carried tab or pane is drawn as.
pub enum DockPreviewHandle {
    /// Itself, under the pointer, over no page.
    Floating {
        title: Memo<String>,
        icons: Memo<Vec<Glyph>>,
    },
    /// The pane that a drop on the place it is over would show it in: its row of tabs and its page.
    Opening {
        content: NodeId,
        shape: Memo<DockPlateShape>,
    },
    /// The page of one never opened, in the pane that a drop would show it in.
    Unopened {
        title: Memo<String>,
        icons: Memo<Vec<Glyph>>,
    },
}

pub struct DockChromeHandle {
    /// Whether it is a floating window's own, around all its panes.
    pub window: bool,
    /// Whether it is within another's: a pane's in a floating window, or in another pane.
    pub inside: Memo<bool>,
    pub see_through: Memo<bool>,
    pub content: NodeId,
}

/// Where a pane, or its body, lies.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DockPlateShape {
    /// Whether that is in a floating window.
    pub floating: bool,
    /// The edges of the window, or of the dock itself, it lies along.
    pub edges: InsetSides,
}

/// What a pane lays its shown tab's body on, below or beside its tabs.
pub struct DockPlateHandle {
    pub see_through: Memo<bool>,
    pub shape: Memo<DockPlateShape>,
    pub body: NodeId,
}

/// The way back from the page a pane shows.
#[derive(Clone, Copy)]
pub struct DockBackHandle {
    /// The name of the page back goes to, if it goes from here.
    pub back: Memo<Option<String>>,
    pub go_back: Callback<()>,
}

/// Where the page a pane shows is.
#[derive(Clone, Copy)]
pub struct DockPathHandle {
    /// The places above the page, from the outermost, read only where they are shown.
    pub places: Func<(), Vec<DockPathPlace>>,
    pub go_to: Callback<usize>,
    /// How much longer its row is than the tabs in it, these places among them.
    pub spare: Memo<f32>,
    pub test_prefix: Memo<String>,
}

/// How long a row of tabs is, and how long its tabs are.
#[derive(Clone, Copy)]
struct RowLength {
    strip: NodeRef,
    tabs: Signal<f32>,
}

impl RowLength {
    fn new() -> Self {
        let (strip, tabs) = (NodeRef::new(), create_signal(0.0));
        Self { strip, tabs }
    }

    fn heard(self, position: ScrollPosition) {
        if self.tabs.get_untracked() != position.content {
            self.tabs.set(position.content);
        }
    }

    fn spare(self) -> Memo<f32> {
        create_memo(move || {
            // Heard once the strip is there.
            let tabs = self.tabs.get();
            let row = self.strip.try_get().and_then(|strip| measure(strip).get());
            row.map_or(0.0, |row| row.width() - tabs)
        })
    }
}

pub struct DockBarHandle {
    /// Whether it is a floating window's title bar.
    pub window: bool,
    pub vertical: bool,
    pub icons_only: Memo<bool>,
    pub grip: Option<NodeId>,
    pub tabs: Option<NodeId>,
    pub title: Memo<String>,
    /// To the page that stands beside the panes, where the bar is a pane's.
    pub beside: Option<DockBesideHandle>,
    /// From the page shown, where the bar is a pane's.
    pub back: Option<DockBackHandle>,
    pub closable: Memo<bool>,
    pub menu: Memo<Vec<MenuNode>>,
    pub close: Callback<()>,
    pub test_prefix: String,
}

pub struct DockStripHandle {
    pub direction: Direction,
    pub tabs: NodeId,
    /// Whether it has no tabs.
    pub bare: Memo<bool>,
    /// Whether its bar, a floating window's, ends with it: at the end of a row, at the foot of a
    /// sidebar.
    pub last: Memo<bool>,
    /// Every tab of the strip as a row that shows it, the shown one chosen: what a face offers
    /// in a menu while the strip is too short for its tabs (row ids `tab.<tab>`, `group.<index>`).
    pub menu: Memo<Vec<MenuNode>>,
    /// Told where the scroll the face puts the tabs in is, as it changes: the shown tab is kept in
    /// sight by it.
    pub on_scroll: Callback<ScrollPosition>,
    pub test_prefix: String,
}

pub struct DockSplitterHandle {
    pub direction: Direction,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
}

pub struct DockGripHandle {
    pub floating: bool,
    pub vertical: bool,
    pub locked: Memo<bool>,
}

/// The bar of a stacked dock, drawn over the top of its pages, which it stays still over as they slide.
/// The room it takes, with what its face leaves around it, is offered to each page as insets. What it
/// holds of a page fades as far as that page has slid.
pub struct DockStackHandle {
    /// What the test ids of the bar start with, which tells the bars of two pages apart.
    pub test_prefix: Memo<String>,
    pub page: DockStackPage,
    /// The page beneath or beside the one shown while they move, and what the bar holds of it.
    pub beneath: Memo<Option<TabId>>,
    pub beneath_page: Func<TabId, DockStackPage>,
    pub moving: Memo<Option<PageMove>>,
    /// How far the menu of the page shown is there: with the page, or from where that was as the
    /// menu came.
    pub offered: Memo<f32>,
    pub back: Callback<()>,
    /// Swipes the page to the document beside it in its tab.
    pub swipe: Callback<DragGesture>,
    pub open_switcher: Callback<()>,
    /// Whether the switcher is open.
    pub switching: ReadSignal<bool>,
}

/// What covers a page of a stacked dock until it is whole.
pub enum DockCoverHandle {
    /// The page a swipe brings, which the bar does not name yet.
    Beside(DockStackPage),
    /// The page gone to.
    Shown {
        /// Whether to say that it loads.
        late: Memo<bool>,
        /// Whether it moves aside, with another beside it.
        moving: Memo<bool>,
    },
}

/// What a stacked dock's bar holds of one page.
#[derive(Clone, Copy, PartialEq)]
pub struct DockStackPage {
    pub title: Memo<String>,
    pub notice: Memo<Option<String>>,
    pub icon: Memo<Option<Glyph>>,
    /// The name of the page back goes to, if it goes from this one.
    pub back: Memo<Option<String>>,
    pub menu: Memo<Vec<MenuNode>>,
    pub marks: Memo<Option<DockMarks>>,
}

/// Which of the documents of its tab a page is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockMarks {
    pub tab: Entry,
    pub count: usize,
    pub at: usize,
}

pub struct DockSwitcherHandle {
    pub open: ReadSignal<bool>,
    pub close: Callback<()>,
    /// The places above the page shown, from the outermost, read only while it is open.
    pub places: Func<(), Vec<DockPathPlace>>,
    pub go_to: Callback<usize>,
    /// The documents of the tab shown, in its order.
    pub documents: Memo<Vec<Entry>>,
    /// Whether another may be added to them.
    pub adds: Memo<bool>,
    /// Asks for one to add.
    pub add: Callback<()>,
    /// The other tabs, the one shown last first.
    pub tabs: Memo<Vec<Entry>>,
    /// The tabs closed before that can be opened again.
    pub closed: Memo<Vec<TabId>>,
    /// The tabs that are always there.
    pub fixed: Memo<Vec<Entry>>,
    pub card: Func<Entry, DockSwitcherCardHandle>,
    pub closed_card: Func<TabId, DockSwitcherCardHandle>,
}

pub struct DockSwitcherCardHandle {
    pub test_key: String,
    pub title: Memo<String>,
    pub icon: Memo<Option<Glyph>>,
    pub current: Memo<bool>,
    pub closable: bool,
    pub menu: Memo<Vec<MenuNode>>,
    pub pick: Callback<()>,
    pub close: Callback<()>,
    /// The document a hold on it lifts, to be put on a half of the page (`DockCarriedCard`).
    pub carry: Option<DockCardCarry>,
}

thread_local! {
    static NEXT_DOCK: Cell<u64> = const { Cell::new(1) };
}

#[derive(Clone, Copy)]
struct TabBar {
    strip: NodeRef,
    tabs: NodeRef,
}

#[derive(Clone, Copy)]
struct State {
    state: Binding<DockState>,
    /// How many times `state` has changed.
    edits: Memo<u64>,
    /// The tab or pane this dock carries, if the board carries one of it (a tool bar
    /// carried at once is `carried_bar`'s).
    carried: Memo<Option<DockDragged>>,
    on_close: Callback<TabId>,
    on_add: Callback<TabId>,
    on_rename: Callback<(TabId, String)>,
    on_open: Callback<TabId>,
    /// This dock among the others in the document, for its carries (`DockCarry`).
    id: u64,
    /// Where a carried tab or pane would land, once `DockTiles` has made its drop site
    /// (`State::follow_place`).
    place_now: Signal<Option<Memo<Option<fluid::DockPlace>>>>,
    /// The place a tab bar parts for a carried tab or pane of this dock, which the rest of
    /// the dock parts for too.
    bar_place: Signal<Option<fluid::DockPlace>>,
    /// The tab it asked for, as that was dropped on it, until it has that.
    landing: Signal<Option<Landing>>,
    title: Func<TabId, String>,
    group_title: Func<GroupId, Option<String>>,
    path: Func<TabId, Vec<DockPathPlace>>,
    on_path: Callback<(TabId, usize)>,
    icon: Func<TabId, Option<Glyph>>,
    picture: Func<TabId, Option<Image>>,
    unread: Func<TabId, u32>,
    closable: Func<TabId, bool>,
    adds: Func<TabId, bool>,
    may_rename: Func<TabId, bool>,
    /// The entry of a bar whose name is edited in its tab.
    naming: Signal<Option<Entry>>,
    /// `None` of a tab that isn't declared, as one in a layout just restored may not be yet.
    back_closes: Func<TabId, Option<bool>>,
    closed: Memo<Vec<DockDeclaredClosed>>,
    lifted: Memo<Vec<DockDeclaredLifted>>,
    menu: RenderFn<PopupHandle, NodeId>,
    drag_modifier: Memo<Option<Modifiers>>,
    menus: Signal<DockMenus>,
    openings: Signal<DockOpenings>,
    /// Whether the list of its tabs is open, where it shows one at a time (`DockStack`).
    switching: Signal<bool>,
    page_tops: Signal<DockPageTops>,
    notice: Func<TabId, Option<String>>,
    may_fullscreen: Func<TabId, bool>,
    may_hide: Func<TabId, bool>,
    thickness: f32,
    reach: f32,
    tab_spacing: f32,
    back_shade: Memo<Color>,
    page_edge: RenderFn<Beside, NodeId>,
    icon_sidebar_width: Memo<f32>,
    rect: ReadSignal<Rect>,
    outer: ReadSignal<Vec2>,
    dock_body: NodeRef,
    dock_pane: NodeRef,
    opens: ReadSignal<bool>,
    home: WindowHandle,
    /// The window each kept panel was last shown in.
    shown_in: Signal<HashMap<Held, WindowHandle>>,
    placements: Signal<HashMap<SurfaceId, WindowPlacement>>,
    panes: Stored<RefCell<HashMap<Tree, NodeRef>>>,
    windows: Stored<RefCell<HashMap<SurfaceId, NodeRef>>>,
    /// Each shown dialog's layer, which a carried tab's places count as the dock's own.
    dialog_layers: Stored<RefCell<HashMap<TabId, NodeRef>>>,
    stacked: Stored<RefCell<HashMap<SurfaceId, NodeRef>>>,
    fullscreen_layer: NodeRef,
    fullscreen_window: NodeRef,
    bars: Stored<RefCell<HashMap<LeafId, TabBar>>>,
    /// The panels built now, kept by the dock's `KeepAlive` (`Held::Panel`).
    panels: Signal<HashMap<TabId, NodeId>>,
    /// How large each panel was last laid out but in a carry of the dock's, which reads only those
    /// shown (`State::size_held`).
    panel_sizes: Stored<RefCell<HashMap<TabId, Vec2>>>,
    /// How many views show each tab's panel now: panes and the fullscreen view, not the back
    /// preview, which only pictures the page a back gesture goes to.
    showing: Stored<RefCell<HashMap<TabId, usize>>>,
    /// The tabs whose own dock joined this one, shown as that dock's tabs.
    hosts: Memo<Vec<TabId>>,
    /// Whether the dock is shown, which its panels read as their `kept_shown()`: what a tab's
    /// content holds outside itself is a dock joined into this one, which a pane showing another
    /// tab, or building its view again, must not make it let go.
    shown: Memo<bool>,
    handles: Signal<HashMap<TabId, (NodeRef, bool)>>,
    /// The menu last asked for (`DockTabControl::open_menu`): which ask it was, whose menu, and
    /// where.
    asked_menu: Signal<Option<(u64, TabId, Pos2)>>,
    owner: Stored<Option<ScopeContext>>,
    tab: RenderFn<DockTabHandle, NodeId>,
    content: RenderFn<TabId, NodeId>,
    empty: RenderFn<LeafId, NodeId>,
    fullscreen: RenderFn<NodeId, NodeId>,
    away: RenderFn<DockAwayHandle, NodeId>,
    loading: Option<RenderFn<DockCoverHandle, NodeId>>,
    chrome: RenderFn<DockChromeHandle, NodeId>,
    plate: RenderFn<DockPlateHandle, NodeId>,
    bar: RenderFn<DockBarHandle, NodeId>,
    splitter: RenderFn<DockSplitterHandle, NodeId>,
    strip: RenderFn<DockStripHandle, NodeId>,
    grip: RenderFn<DockGripHandle, NodeId>,
    preview: RenderFn<DockPreviewHandle, NodeId>,
    stack: Option<RenderFn<DockStackHandle, NodeId>>,
    switcher: Option<RenderFn<DockSwitcherHandle, NodeId>>,
    switch: Option<RenderFn<DockSwitchHandle, NodeId>>,
    mode: Memo<DockMode>,
    dialogs: Memo<Vec<(TabId, TabId)>>,
    dialog: Func<TabId, Option<DialogParts>>,
    dialog_chrome: RenderFn<DockDialogHandle, NodeId>,
    dialog_sheet: Option<RenderFn<DockDialogSheetHandle, NodeId>>,
    curves: DockCurves,
    window_border: f32,
    dialog_frames: Stored<RefCell<HashMap<TabId, NodeRef>>>,
    dialog_bodies: Stored<RefCell<HashMap<TabId, NodeRef>>>,
    dialog_focus: Signal<Option<TabId>>,
    /// The floating tab whose window or dialog the press that comes with the next input moves, or
    /// resizes by an edge (`DockTabControl::carry_window`).
    handed: Signal<Option<(TabId, Option<WindowEdge>)>>,
    attention: Signal<(u64, Option<TabId>)>,
    given: Signal<(u64, Option<TabId>)>,
    forward: Signal<(u64, Option<TabId>)>,
    remembered: Stored<RefCell<HashMap<TabId, NodeId>>>,
    content_keyboard: StoredCell<Option<TabId>>,
    awaiting: StoredCell<Option<Awaiting>>,
    /// Whether the page of each pane is covered, and that of the stack (`State::provide_covered`).
    covered: Stored<RefCell<HashMap<Option<LeafId>, Memo<bool>>>>,
    /// A tab moved while the focus was on it in its bar (`State::focus_on_tab`), by the keyboard
    /// or a pointer whose press focused it, and active in its pane after the move: that pane
    /// gives its panel the keyboard as it shows it, since the tab's row is built again
    /// elsewhere. Set by the move's edit and cleared by the next (`State::edit`). In a carry, the tab
    /// lifted with the keyboard in its page (`State::return_keyboard_after_carry`). Between two pages
    /// over one another, the one shown next (`State::keyboard_between_pages`).
    keyboard_after_move: StoredCell<Option<TabId>>,
    /// The floating windows the focus is in.
    focused_windows: Signal<Vec<SurfaceId>>,
    /// Whether the dock's window has the keyboard (`use_window_keyboard`): another window of its
    /// document taking it (a dialog of the same app) leaves what the dock's tabs held.
    keyboard: Memo<bool>,
    bar_panels: Stored<BarPanels>,
    /// Its `KeepAlive`, which a bar's panel lent to a host is shown from (`lent_bar`).
    keeping: Stored<RefCell<Option<KeepAliveHandle>>>,
    /// The panes that show bars, each with the tab it shows, its body and all of it.
    bar_bodies: Signal<Vec<(Memo<Vec<TabId>>, NodeRef, NodeRef)>>,
    bar_windows: Stored<RefCell<HashMap<TabId, WindowHandle>>>,
    bar_placements: Signal<HashMap<TabId, WindowPlacement>>,
    /// Whether a bar was declared beside its tab, wherever it was moved since.
    bar_beside: Func<TabId, bool>,
    tab_key: Func<TabId, Option<String>>,
    /// A bar the dock carries for a press it relays (`PointerId::Relayed`: an app's grip, or a
    /// grip in the window the bar was popped into), and where the bar was laid out at the lift.
    relayed: Signal<Option<(TabId, Rect)>>,
    bar_margin: f32,
    covers: Signal<BarCovers>,
    reveal: reveal::BandReveal,
    /// The displays its bars and floating windows live on (`DockHostLayout::set_displays`), what
    /// its bars leave of each, and their names, by which it knows where a bar is.
    displays: Signal<Vec<DockDisplay>>,
    areas: Memo<Vec<DockArea>>,
    names: Memo<Vec<String>>,
    works: Signal<HashMap<usize, Rect>>,
    /// The trees with no room for a pane beside the others.
    cramped: Signal<beside::Cramped>,
    /// How wide a tree has that room from.
    beside_from: f32,
    over: RenderFn<NodeId, NodeId>,
    /// The host it lends its bars to (`DockHost`'s `bars`): its answers, and where a lent bar's
    /// choices go, which forwards them while the host holds the bar.
    bars_lent: Option<BarsLent>,
    bar_band: RenderFn<DockBarBandHandle, NodeId>,
    lifting: Lifting,
    /// The floating window being dragged or resized, and where it is. The state hears of it once it
    /// is let go, so a drag moves the window and wakes nobody else.
    dragged_window: Signal<Option<(SurfaceId, Rect)>>,
    /// The splits being resized, and the size each is given, of which the state hears as it does
    /// of a window's.
    dragged_splits: Signal<Vec<(SplitId, SplitSize)>>,
    /// How many of its parts are on their way somewhere (`counts_moving`): a tab or pane carried,
    /// a bar whose tabs glide to their places, each tree whose panes spring, and a stacked page that
    /// slides.
    moving: Signal<usize>,
    /// Whether any is.
    in_motion: Memo<bool>,
    /// Whether a back gesture holds the stacked page (`DockHostLayout::holds_page`).
    holding_page: Signal<bool>,
    left_behind: Signal<Vec<TabId>>,
    /// The tabs seen though the state shows others: those of what a pane left (`leaving.rs`) and of
    /// the page beneath one that slides. A joined editor draws only the bodies its host says show.
    lingering: Signal<Vec<TabId>>,
    /// The slide of each page the stacked dock shows, by what it shows it in, while it is stacked.
    slides: Stored<RefCell<HashMap<LeafId, ComponentRef<BackSlideApi>>>>,
    /// What the stacked dock lays its pages out in, and what the window covers of it.
    stack_pane: NodeRef,
    stack_covers: Signal<Sides>,
    dragged_edits: Stored<RefCell<Vec<Box<dyn FnOnce(&mut DockState)>>>>,
}

impl DockTabDriver for State {
    fn shown(&self, tab: TabId) -> bool {
        let mode = self.mode.get();
        self.cramped.with(|cramped| {
            let shown = |state: &DockState| beside::shown_tabs(state, mode, cramped);
            self.state.with(shown).contains(&tab)
        })
    }

    fn handle(&self, tab: TabId) -> Option<NodeId> {
        if !self.panels.is_alive() {
            return None;
        }
        let mut tab = tab;
        let mut seen = Vec::new();
        loop {
            let held = self
                .handles
                .with(|handles| handles.get(&tab).and_then(|(node, _)| node.try_get()));
            if let Some(node) = held {
                return Some(node);
            }
            seen.push(tab);
            tab = self
                .dialog_parent(tab)
                .filter(|parent| !seen.contains(parent))?;
        }
    }

    fn covers(&self, tab: TabId) -> Vec<Rect> {
        if !self.panels.is_alive() {
            return Vec::new();
        }
        let mut covers = self.covers.with(|covers| {
            let covers = covers.iter().filter(|((covered, ..), _)| *covered == tab);
            covers.map(|(_, rect)| *rect).collect::<Vec<_>>()
        });
        if let Some(lent) = self.bars_lent {
            lent.hosted.with(|hosted| {
                if let Some(hosted) = hosted {
                    covers.extend(hosted.covers_of(tab));
                }
            });
        }
        covers
    }

    fn fullscreen(&self, tab: TabId) -> bool {
        self.state.with(|state| state.fullscreen() == Some(tab))
    }

    fn enter_fullscreen(&self, tab: TabId) {
        if self.panels.is_alive() {
            self.edit(|state| state.set_fullscreen(Some(tab)));
        }
    }

    fn leave_fullscreen(&self, tab: TabId) {
        if self.panels.is_alive() {
            State::leave_fullscreen(self, tab);
        }
    }

    fn focused(&self, tab: TabId) -> bool {
        if !self.panels.is_alive() {
            return self.state.with(|state| state.focused_tab() == Some(tab));
        }
        match self.dialog_focus.get() {
            Some(dialog) => dialog == tab,
            None => self.state.with(|state| self.focused_tab(state)) == Some(tab),
        }
    }

    fn attention(&self, tab: TabId) -> Option<u64> {
        if !self.panels.is_alive() {
            return None;
        }
        self.attention
            .with(|(count, target)| (*target == Some(tab)).then_some(*count))
    }

    fn show(&self, tab: TabId) {
        if !self.panels.is_alive() {
            return;
        }
        match self.is_dialog(tab) {
            true => self.focus_dialog(tab),
            false => {
                State::show(self, tab);
                self.release_dialog_focus();
            }
        }
    }

    fn content_focused(&self, tab: TabId) {
        if !self.panels.is_alive() {
            return;
        }
        // A view of a tab's content that takes the keyboard while no view shows its built panel
        // (an app putting it back on a popup's trigger as a press on another tab closes the
        // popup) does not show the tab again; a tab whose own dock joined shows as its tabs.
        let built = self
            .panels
            .with_untracked(|panels| panels.contains_key(&tab));
        let showing = self
            .showing
            .value()
            .borrow()
            .get(&tab)
            .copied()
            .unwrap_or(0);
        if built && showing == 0 && !self.hosts.with_untracked(|hosts| hosts.contains(&tab)) {
            return;
        }
        self.content_keyboard.set(Some(tab));
        self.awaiting.set(None);
        DockTabDriver::show(self, tab);
    }

    fn window_size(&self, tab: TabId) -> Option<Vec2> {
        if !self.panels.is_alive() {
            return None;
        }
        self.state.with_untracked(|state| {
            let surface = state.find(tab)?.surface;
            (state.surface_tabs(surface) == [tab]).then_some(())?;
            state.window_rect(surface).map(|rect| rect.size())
        })
    }

    fn resize_window(&self, tab: TabId, size: Vec2) {
        if !self.panels.is_alive() {
            return;
        }
        self.edit(|state| {
            let Some(surface) = state.find(tab).map(|position| position.surface) else {
                return;
            };
            if state.surface_tabs(surface) != [tab] {
                return;
            }
            if let Some(rect) = state.window_rect(surface) {
                state.set_window_rect(surface, Rect::from_min_size(rect.min, size));
            }
        });
    }

    fn carry_window(&self, tab: TabId, edge: Option<WindowEdge>) {
        if !self.panels.is_alive() {
            return;
        }
        let surface = self
            .state
            .with_untracked(|state| state.find(tab).map(|position| position.surface));
        let floats = match surface {
            Some(surface) => self.stacked.value().borrow().contains_key(&surface),
            None => {
                let sheeted = matches!(
                    self.mode.get_untracked(),
                    DockMode::Stacked | DockMode::Compact
                );
                !sheeted && untrack(|| self.is_dialog(tab))
            }
        };
        if floats {
            let handed = self.handed;
            handed.set(Some((tab, edge)));
            // Its press comes with what the dock hears next, taken there or by what lies over it.
            after_input(move || {
                if handed.is_alive() {
                    handed.set(None);
                }
            });
        }
    }

    fn take_keyboard(&self, tab: TabId) {
        if self.panels.is_alive() {
            self.give_keyboard(tab);
        }
    }

    fn open_menu(&self, tab: TabId, at: Pos2) {
        if self.panels.is_alive() {
            let asked = self.asked_menu.get_untracked();
            let asked = asked.map_or(0, |(asked, ..)| asked + 1);
            self.asked_menu.set(Some((asked, tab, at)));
        }
    }

    fn hide_window(&self, tab: TabId) {
        if self.panels.is_alive() {
            let root = untrack(|| self.dialog_root(tab)).unwrap_or(tab);
            if untrack(|| self.may_hide.call(root)) {
                self.edit(|state| hide_floating(state, root));
            }
        }
    }

    fn brought_forward(&self, tab: TabId) -> Option<u64> {
        if !self.panels.is_alive() {
            return None;
        }
        self.forward
            .with(|(count, target)| (*target == Some(tab)).then_some(*count))
    }

    fn keyboard(&self, tab: TabId) -> Option<u64> {
        if !self.panels.is_alive() {
            return None;
        }
        self.given
            .with(|(count, target)| (*target == Some(tab)).then_some(*count))
    }
}

impl State {
    /// What the press now down on a floating window or dialog of one of `tabs` is for, if it was
    /// handed to it (`carry_window`): to move it, or to resize it by an edge.
    fn handed_to(&self, tabs: impl Fn(TabId) -> bool) -> Option<Option<WindowEdge>> {
        let (tab, edge) = self.handed.get_untracked()?;
        tabs(tab).then_some(edge)
    }

    fn tab_control(&self, tab: TabId) -> DockTabControl {
        DockTabControl::local(tab, Rc::new(*self))
    }

    fn edit(&self, change: impl FnOnce(&mut DockState)) {
        // A move's hand-over of the keyboard lasts only for the edit that made it, a carry's until it
        // ends (`return_keyboard_after_carry`).
        if self.carried.get_untracked().is_none() {
            self.keyboard_after_move.set(None);
        }
        let current = self.state.get_untracked();
        let mut next = current.clone();
        change(&mut next);
        if next == current {
            return;
        }
        self.keyboard_between_pages(&current, &next);
        self.state.set(next);
    }

    fn drag_window(&self, window: SurfaceId, to: Rect) {
        self.dragged_window.set(Some((window, to)));
    }

    /// Lets go of `window`, where it was dragged to if it `keeps` that.
    fn drop_window(&self, window: SurfaceId, keeps: bool) {
        let dragged = self.dragged_window.get_untracked();
        let Some((_, rect)) = dragged.filter(|(dragged, _)| *dragged == window) else {
            return;
        };
        if keeps {
            self.edit(|state| state.set_window_rect(window, rect));
        }
        self.dragged_window.set(None);
    }

    fn drag_split(&self, split: SplitId, to: SplitSize) {
        let to = to.clamped();
        let same = |held: &&(SplitId, SplitSize)| held.0 == split;
        let there = self
            .dragged_splits
            .with_untracked(|splits| splits.iter().find(same).map(|(_, size)| *size));
        if there != Some(to) {
            self.dragged_splits.update(|splits| {
                splits.retain(|(held, _)| *held != split);
                splits.push((split, to));
            });
        }
    }

    /// Lets go of `split`, at the size it was dragged to where it `keeps` that.
    fn drop_split(&self, split: SplitId, keeps: bool) {
        let dragged = self.dragged_splits.with_untracked(|splits| {
            let mut splits = splits.iter();
            splits.find(|(held, _)| *held == split).copied()
        });
        let Some((_, size)) = dragged else {
            return;
        };
        let ends = (split == SplitId::HALVES)
            .then(|| untrack(|| self.half_left()))
            .flatten();
        if keeps {
            self.edit(|state| match ends {
                Some(left) => state.show_half(left),
                None => state.set_split_size(split, size),
            });
        }
        self.dragged_splits
            .update(|splits| splits.retain(|(held, _)| *held != split));
    }

    /// The shape of `tree` as `state` has it, its splits as they are dragged to, without the pane
    /// it has no room for beside the others; tracked.
    fn shape(&self, state: &DockState, tree: Tree) -> Option<DockShape> {
        let shape = tree_shape(state, tree)?;
        let shape = match self.pane_over(state, tree) {
            Some(pane) => shape.without(pane)?,
            None => shape,
        };
        Some(self.dragged(shape))
    }

    /// `shape` with its splits as they are dragged to; tracked.
    fn dragged(&self, shape: DockShape) -> DockShape {
        self.dragged_splits.with(|splits| {
            let dragged = splits.iter();
            dragged.fold(shape, |shape, (split, size)| shape.resized(*split, *size))
        })
    }

    /// Where `shape` puts the panes and splitters of `tree` in `area`.
    fn layout_tree(&self, state: &DockState, tree: Tree, area: Rect) -> DockLayout {
        let shape = untrack(|| self.shape(state, tree));
        shape.map_or_else(DockLayout::default, |shape| {
            shape.layout(area, self.thickness)
        })
    }

    fn drag_edit(&self, change: impl FnOnce(&mut DockState) + 'static) {
        let queued = self.dragged_edits.value();
        let mut queued = queued.borrow_mut();
        queued.push(Box::new(change));
        if queued.len() > 1 {
            return;
        }
        let dock = *self;
        after_input(move || {
            let Some(changes) = dock
                .dragged_edits
                .try_with(|edits| std::mem::take(&mut *edits.borrow_mut()))
            else {
                return;
            };
            dock.edit(|state| {
                for change in changes {
                    change(state);
                }
            });
        });
    }

    fn test_key(&self, tab: TabId) -> String {
        untrack(|| self.tab_key.call(tab)).unwrap_or_else(|| tab.value().to_string())
    }

    /// A tab's title; an untitled one (an editor's stage) is named after the tab it stands in for.
    fn title(&self, tab: TabId) -> String {
        let title = self.title.call(tab);
        match title.is_empty() {
            true => match self.standing(tab) {
                standing if standing != tab => self.title.call(standing),
                _ => title,
            },
            false => title,
        }
    }

    pub(crate) fn notice(&self, tab: TabId) -> Option<String> {
        self.notice.call(tab)
    }

    /// The tabs of `entry`: a tab's own, whatever the state is, and a group's as it changes.
    fn entry_tabs(&self, entry: Entry) -> Vec<TabId> {
        match entry {
            Entry::Tab(tab) => vec![tab],
            Entry::Group(group) => self.state.with(|state| state.group_tabs(group)),
        }
    }

    /// Whether a bar offers to close its pane or window: when every tab it shows is closable.
    fn all_closable(&self, leaves: impl Fn(&DockState) -> Vec<LeafId> + 'static) -> Memo<bool> {
        let dock = *self;
        create_memo(move || {
            let entries = dock.state.with(|state| {
                leaves(state)
                    .into_iter()
                    .flat_map(|leaf| state.entries(leaf))
                    .collect::<Vec<_>>()
            });
            !entries.is_empty() && entries.iter().all(|entry| dock.entry_closable(*entry))
        })
    }

    fn icon(&self, tab: TabId) -> Option<Glyph> {
        self.icon.call(tab)
    }

    /// The tab `tab` stands in for (`DockState::standing_in`): a joined editor's stage names, counts
    /// and closes as its document's tab.
    fn standing(&self, tab: TabId) -> TabId {
        self.state.with(|state| state.standing_in(tab))
    }

    fn standing_tab(&self, entry: Entry) -> Option<TabId> {
        match entry {
            Entry::Tab(tab) => Some(tab),
            Entry::Group(group) => self.state.with(|state| state.stands_for(group)),
        }
    }

    /// The documents of `entry` (`DockState::documents`), the one shown last first.
    fn documents(&self, entry: Entry) -> Vec<Entry> {
        self.documents_in(None, entry)
    }

    /// Those of `entry` in the state `after` a drop, if there is one, else as it is.
    fn documents_in(&self, after: Option<&DockState>, entry: Entry) -> Vec<Entry> {
        // Read without the state, so that a change of it wakes no tab of one document.
        if let Entry::Tab(_) = entry {
            return vec![entry];
        }
        let read = |state: &DockState| {
            let mut documents = state.documents(entry);
            let shown = state.documents_of(entry).shown();
            documents.sort_by_key(|document| *document != shown);
            documents
        };
        match after {
            Some(after) => read(after),
            None => self.state.with(read),
        }
    }

    /// The tab a document goes by: itself, or the one its joined dock took the place of.
    fn document_tab(&self, document: Entry) -> Option<TabId> {
        match document {
            Entry::Tab(tab) => Some(tab),
            Entry::Group(_) => self.state.with(|state| state.goes_by(document)),
        }
    }

    fn entry_unread(&self, entry: Entry) -> u32 {
        let documents = self.documents(entry).into_iter();
        documents
            .filter_map(|document| self.document_tab(document))
            .map(|tab| self.unread.call(tab))
            .sum()
    }

    fn entry_picture(&self, entry: Entry) -> Option<Image> {
        self.document_tab(entry)
            .and_then(|tab| self.picture.call(tab))
    }

    fn entry_icons(&self, entry: Entry) -> Vec<Glyph> {
        self.entry_icons_in(None, entry)
    }

    fn entry_icons_in(&self, after: Option<&DockState>, entry: Entry) -> Vec<Glyph> {
        let documents = self.documents_in(after, entry).into_iter();
        documents
            .filter_map(|document| self.icon(self.document_tab(document)?))
            .take(TAB_ICONS)
            .collect()
    }

    fn dragged_icons(&self, dragged: DockDragged) -> Vec<Glyph> {
        match dragged {
            DockDragged::Entry(entry) | DockDragged::Lifted(entry) => self.entry_icons(entry),
            DockDragged::Bar(_) => Vec::new(),
            DockDragged::Pane(leaf) => {
                let shown = self.state.with(|state| state.active_entry(leaf));
                shown.map_or_else(Vec::new, |entry| self.entry_icons(entry))
            }
        }
    }

    fn entry_title(&self, entry: Entry) -> String {
        self.entry_title_in(None, entry)
    }

    fn entry_title_in(&self, after: Option<&DockState>, entry: Entry) -> String {
        match entry {
            Entry::Tab(tab) => self.title(tab),
            Entry::Group(group) => {
                if let Some(title) = self.group_title.call(group) {
                    return title;
                }
                let documents = self.documents_in(after, entry);
                match documents.first() {
                    Some(shown) if *shown != entry => {
                        several(self.entry_title(*shown), documents.len())
                    }
                    _ => (self.document_tab(entry)).map_or_else(String::new, |tab| self.title(tab)),
                }
            }
        }
    }

    fn leaf_menu(&self, leaf: Option<LeafId>) -> Memo<Vec<MenuNode>> {
        let dock = *self;
        create_memo(move || {
            let tabs = leaf.map(|leaf| dock.state.with(|state| state.menu_tabs(leaf)));
            let mut items: Vec<MenuNode> = Vec::new();
            for tab in tabs.unwrap_or_default() {
                // A tab and the one hosting it may offer the same entries (a workspace adds its
                // block's References and Access to both): each shows once.
                let listed: be_lib_stable_hash::HashSet<String> = items
                    .iter()
                    .filter_map(|node| node.id().map(str::to_owned))
                    .collect();
                let more = dock_menu_items(dock.menus.read_only(), Some(tab)).into_iter();
                let more = more.filter(|node| node.id().is_none_or(|id| !listed.contains(id)));
                items.push(MenuNode::Separator);
                items.extend(more);
            }
            tidy_menu(items)
        })
    }

    /// Counts a view showing `tab`'s panel for as long as the scope it is called in lasts.
    fn count_showing(&self, tab: TabId) {
        *self.showing.value().borrow_mut().entry(tab).or_default() += 1;
        let showing = self.showing;
        on_cleanup(move || {
            if !showing.is_alive() {
                return;
            }
            let held = showing.value();
            let mut showing = held.borrow_mut();
            if let Some(count) = showing.get_mut(&tab) {
                *count -= 1;
                if *count == 0 {
                    showing.remove(&tab);
                }
            }
        });
    }

    /// Counts `tabs` among those seen for as long as the scope it is called in lasts.
    fn linger(&self, tabs: Vec<TabId>) {
        let lingering = self.lingering;
        lingering.update(|held| held.extend(&tabs));
        on_cleanup(move || {
            if lingering.is_alive() {
                lingering.update(|held| {
                    for tab in &tabs {
                        if let Some(at) = held.iter().position(|held| held == tab) {
                            held.remove(at);
                        }
                    }
                });
            }
        });
    }

    /// Shows the panel `held` in the window this is called in, building it if it isn't kept.
    fn kept(&self, held: Held, within: Option<KeepAliveHandle>) -> NodeId {
        let window = use_window().unwrap_or(self.home);
        if self
            .shown_in
            .with_untracked(|shown| shown.get(&held) != Some(&window))
        {
            self.shown_in.update(|shown| {
                shown.insert(held, window);
            });
        }
        let dock = *self;
        view! {
            <Kept key={held} within={within}>|| {
                dock.follow_window(held);
                match held {
                    Held::Panel(tab) => dock.build_panel(tab),
                    Held::Bar(bar) => dock.build_bar_panel(bar),
                }
            }</Kept>
        }
    }

    /// Makes the window what is built from here on is in whichever `held` is shown in: a panel is
    /// built once and moves between the dock's windows.
    fn follow_window(&self, held: Held) {
        let shown_in = self.shown_in;
        provide_window(WindowHandle::following(self.home.id, move || {
            shown_in.with(|shown| shown.get(&held).copied())
        }));
        on_cleanup(move || {
            if shown_in.is_alive() {
                shown_in.update(|shown| {
                    shown.remove(&held);
                });
            }
        });
    }

    /// Builds `tab`'s panel, in the scope of the `Kept` that keeps it (`kept`).
    fn build_panel(&self, tab: TabId) -> NodeId {
        let control = self.tab_control(tab);
        provide_context(DockTabMenu {
            tab,
            menu: self.menus,
        });
        provide_context(DockTabOpening {
            tab,
            openings: self.openings,
        });
        provide_context(DockTabPageTop {
            tab,
            tops: self.page_tops,
        });
        control.provide();
        provide_kept_shown(self.shown);
        beui_components_unstyled::provide_frame_anchor(create_memo(move || control.anchor()));
        let panel = self.content.call(tab);
        untrack(|| {
            self.panels.update(|panels| {
                panels.insert(tab, panel);
            })
        });
        let (panels, remembered, awaiting) = (self.panels, self.remembered, self.awaiting);
        let sizes = self.panel_sizes;
        on_cleanup(move || {
            if awaiting
                .try_get()
                .flatten()
                .is_some_and(|given| given.tab == tab)
            {
                awaiting.set(None);
            }
            if panels.is_alive() {
                panels.update(|panels| {
                    panels.remove(&tab);
                });
            }
            if remembered.is_alive() {
                remembered.value().borrow_mut().remove(&tab);
            }
            sizes.try_with(|sizes| sizes.borrow_mut().remove(&tab));
        });
        panel
    }

    /// Whether `tab`'s panel is yet to be built, or holds something yet to open (`dock_opening`).
    fn unopened(&self, tab: TabId) -> bool {
        self.panels.with(|panels| !panels.contains_key(&tab)) || self.opening(tab)
    }

    /// Whether the page of the stack that shows `tab` has its whole picture, its bars with it.
    fn whole(&self, tab: TabId) -> bool {
        self.state.with(|state| state.fullscreen() == Some(tab))
            || (!self
                .page_tabs(tab)
                .into_iter()
                .any(|tab| self.unopened(tab))
                && !self.page_bars(tab).into_iter().any(|bar| self.opening(bar)))
    }

    /// The bars seen around the page of the stack that shows `tab`.
    fn page_bars(&self, tab: TabId) -> Vec<TabId> {
        self.state.with(|state| {
            let owners = state.page_owners(tab).into_iter();
            let bars = owners.flat_map(|owner| state.bars_of(Some(owner)));
            bars.filter(|bar| !state.is_bar_hidden(*bar)).collect()
        })
    }

    /// The tabs seen on the page of the stack that shows `tab`: of a joined editor its stage, and
    /// the one its gathered panes show.
    fn page_tabs(&self, tab: TabId) -> Vec<TabId> {
        self.state.with(|state| match state.compact_tree_of(tab) {
            Some(tree) => {
                let gathered = state
                    .gathered_shown(tree)
                    .filter(|_| !state.is_folded(tree));
                state.stage_tab(tree).into_iter().chain(gathered).collect()
            }
            None => vec![tab],
        })
    }

    fn opening(&self, tab: TabId) -> bool {
        self.openings
            .with(|openings| openings.iter().any(|(held, _)| *held == tab))
    }

    fn open_scope(&self) -> Scope {
        self.owner
            .with(|owner| owner.as_ref().and_then(ScopeContext::child))
            .unwrap_or_else(Scope::detached)
    }

    fn pane_rect(&self, tree: Tree) -> Option<Rect> {
        self.panes
            .value()
            .borrow()
            .get(&tree)?
            .try_get()
            .and_then(window_rect)
    }

    fn raise_window(&self, window: NodeRef) {
        self.raise_window_of(window, None);
    }

    fn raise_window_of(&self, window: NodeRef, surface: Option<SurfaceId>) {
        let Some(window) = window.try_get() else {
            return;
        };
        let holds = surface.is_some_and(|surface| {
            self.state.with_untracked(|state| {
                state
                    .fullscreen()
                    .is_some_and(|shown| state.surface_tabs(surface).contains(&shown))
            })
        });
        let in_front = holds || self.fullscreen_in_front();
        window.raise_overlay();
        for fullscreen in [self.fullscreen_layer, self.fullscreen_window] {
            if let Some(fullscreen) = fullscreen.try_get().filter(|_| in_front) {
                fullscreen.raise_overlay();
            }
        }
    }

    fn restack(&self, from: SurfaceId) {
        let order = self.state.with_untracked(DockState::windows);
        let Some(at) = order.iter().position(|surface| *surface == from) else {
            return;
        };
        let raised: Vec<(SurfaceId, NodeRef)> = self
            .stacked
            .value()
            .borrow()
            .iter()
            .map(|(surface, overlay)| (*surface, *overlay))
            .collect();
        for surface in &order[at..] {
            if let Some((_, overlay)) = raised.iter().find(|(held, _)| held == surface) {
                self.raise_window_of(*overlay, Some(*surface));
            }
        }
    }

    fn surface_rect(&self, surface: SurfaceId) -> Option<Rect> {
        let window = self
            .windows
            .value()
            .borrow()
            .get(&surface)
            .and_then(NodeRef::try_get);
        match window {
            Some(window) => window_rect(window),
            None => self.pane_rect(Tree::Surface(surface)),
        }
    }

    fn window_bar(&self, surface: SurfaceId) -> Option<HitRegion> {
        let pane = self
            .panes
            .value()
            .borrow()
            .get(&Tree::Surface(surface))?
            .try_get()?;
        let window = self
            .windows
            .value()
            .borrow()
            .get(&surface)
            .and_then(NodeRef::try_get)
            .unwrap_or(pane);
        let mut bar =
            HitRegion::rect(follow_window_rect(window)?).without(follow_window_rect(pane)?);
        for leaf in self.state.with(|state| state.leaves(surface)) {
            let tabs = self
                .bars
                .value()
                .borrow()
                .get(&leaf)
                .and_then(|bar| bar.tabs.try_get());
            for tab in tabs.map(|tabs| tabs.children()).unwrap_or_default() {
                if let Some(rect) = follow_window_rect(drawn_child(tab).unwrap_or(tab)) {
                    bar = bar.without(rect);
                }
            }
        }
        Some(bar)
    }

    fn tab_rects(&self, leaf: LeafId) -> Vec<Rect> {
        let Some(node) = self
            .bars
            .value()
            .borrow()
            .get(&leaf)
            .and_then(|bar| bar.tabs.try_get())
        else {
            return Vec::new();
        };
        // Where each tab is drawn: one still gliding into place is drawn off its laid-out
        // rect, which then shows nothing.
        node.children()
            .into_iter()
            .filter_map(|tab| window_rect(drawn_child(tab).unwrap_or(tab)))
            .collect()
    }

    fn over_window_bar(&self, surface: SurfaceId, pos: Pos2) -> bool {
        let Some(pane) = self.pane_rect(Tree::Surface(surface)) else {
            return false;
        };
        if pane.contains(pos) {
            return false;
        }
        let leaves = self.state.get_untracked().leaves(surface);
        !leaves
            .into_iter()
            .flat_map(|leaf| self.tab_rects(leaf))
            .any(|tab| tab.contains(pos))
    }

    fn bar_rect(&self, leaf: LeafId) -> Option<Rect> {
        self.bars
            .value()
            .borrow()
            .get(&leaf)?
            .strip
            .try_get()
            .and_then(window_rect)
    }

    fn toggle_vertical(&self, leaf: LeafId) {
        self.edit(|state| {
            let vertical = state.is_vertical(leaf);
            state.set_vertical(leaf, !vertical);
        });
    }

    fn pane_test_id(&self, prefix: &str, leaf: LeafId) -> String {
        match self
            .state
            .with_untracked(|state| state.pane_key(leaf).map(str::to_owned))
        {
            Some(key) if !is_made(&key) => format!("{prefix}.{key}"),
            _ => prefix.to_owned(),
        }
    }

    fn splitter_test_id(&self, split: SplitId) -> String {
        if split == SplitId::HALVES {
            return "dock.halves.splitter".to_owned();
        }
        match self
            .state
            .with_untracked(|state| state.split_key(split).map(str::to_owned))
        {
            Some(key) if !is_made(&key) => format!("dock.splitter.{key}"),
            _ => "dock.splitter".to_owned(),
        }
    }

    fn toggle_icons_only(&self, leaf: LeafId) {
        self.edit(|state| {
            let icons_only = state.is_icons_only(leaf);
            state.set_icons_only(leaf, !icons_only);
        });
    }

    fn toggle_lock(&self, leaf: LeafId) {
        self.edit(|state| {
            if let Some(place) = state.lock_of(leaf) {
                let locked = state.is_locked(&place);
                state.set_locked(place, !locked);
            }
        });
    }

    fn icons_only(&self, leaf: Option<LeafId>) -> Memo<bool> {
        let state = self.state;
        create_memo(move || leaf.is_some_and(|leaf| state.with(|state| state.is_icons_only(leaf))))
    }

    /// How wide `leaf`'s tabs down its side are in `state`; tracked.
    fn sidebar_of(&self, state: &DockState, leaf: LeafId) -> f32 {
        let narrow = self.icon_sidebar_width.get();
        match state.is_icons_only(leaf) {
            true => narrow,
            false => state.sidebar_width(leaf).max(narrow),
        }
    }

    fn sidebar_target(&self, leaf: Option<LeafId>) -> Memo<f32> {
        let dock = *self;
        create_memo(move || match leaf {
            Some(leaf) => dock.state.with(|state| dock.sidebar_of(state, leaf)),
            None => SIDEBAR_WIDTH,
        })
    }

    fn sidebar_width(&self, leaf: Option<LeafId>) -> Memo<f32> {
        let icons_only = self.icons_only(leaf);
        let target = self.sidebar_target(leaf);
        let shown = create_signal(target.get_untracked());
        let from = StoredCell::new(shown.get_untracked());
        let ease = self.curves.ease;
        let animation = create_animation(
            move |frame| {
                let progress = tween(frame.elapsed.as_secs_f32(), SIDEBAR_SECONDS, ease);
                let start = from.get();
                shown.set(start + (target.get_untracked() - start) * progress);
                progress < 1.0
            },
            move || shown.set(target.get_untracked()),
        );
        create_effect_on(
            move || (target.get(), icons_only.get()),
            move |&(width, icons_only), previous| {
                if previous.is_some_and(|&(_, was)| was != icons_only) {
                    from.set(shown.get_untracked());
                    animation.stop();
                    animation.start();
                } else if !animation.running() {
                    shown.set(width);
                }
            },
        );
        create_memo(move || shown.get())
    }

    /// Whether what a pane shows of `tab` lies on no plate, so that what is behind it shows;
    /// tracked.
    fn is_bare(&self, tab: Option<TabId>) -> bool {
        tab.is_some_and(|tab| self.state.with(|state| state.is_see_through(tab)))
    }

    fn plate_shape(&self, pane: LeafId) -> Memo<DockPlateShape> {
        let dock = *self;
        let stage = use_context::<compact::StageEdges>();
        create_memo(move || {
            if dock.mode.get() != DockMode::Tiled {
                return DockPlateShape {
                    floating: false,
                    edges: stage.map_or(InsetSides::ALL, |compact::StageEdges(edges)| edges),
                };
            }
            // Parting for a pane beside it in its tab, the page lies as its pane there would.
            let kept = dock.kept_within(pane);
            let shape = |state: &DockState| {
                let leaf = kept.filter(|kept| state.surface_of(*kept).is_some());
                let leaf = leaf.unwrap_or(pane);
                DockPlateShape {
                    floating: in_window(state, leaf),
                    edges: body_edges(state, leaf),
                }
            };
            // A pane a drop would close keeps its shape while it goes.
            let drawn = dock.drawn(|state| state.surface_of(pane).is_some().then(|| shape(state)));
            drawn.unwrap_or_else(|| dock.state.with(shape))
        })
    }

    /// Whether the tabs of `leaf` are a floating window's own.
    fn floats(&self, leaf: LeafId) -> bool {
        self.state.with_untracked(|state| {
            let surface = state.surface_of(leaf).filter(|_| !state.is_nested(leaf));
            surface.is_some_and(|surface| state.window_rect(surface).is_some())
        })
    }

    /// Whether `tab`, or what it is a dialog of, is in a floating window that can be hidden.
    fn hides(&self, tab: TabId) -> bool {
        let root = untrack(|| self.dialog_root(tab)).unwrap_or(tab);
        let state = self.state;
        untrack(|| self.may_hide.call(root))
            && state.with_untracked(|state| floating_surface(state, root).is_some())
    }

    fn close_tab(&self, tab: TabId) {
        self.on_close.call(tab);
    }

    fn leave_fullscreen(&self, tab: TabId) {
        self.edit(|state| {
            if state.fullscreen() == Some(tab) {
                state.set_fullscreen(None);
            }
        });
    }

    fn toggle_fullscreen(&self, tab: TabId) {
        self.edit(|state| {
            let shown = state.fullscreen() == Some(tab);
            state.set_fullscreen((!shown).then_some(tab));
        });
    }

    fn show(&self, tab: TabId) {
        self.edit(|state| state.show(tab));
    }

    /// Whether going back has the owner of `page` close it.
    fn closes_going_back(&self, page: TabId) -> bool {
        self.closable.call(page) && self.back_closes.call(page) == Some(true)
    }

    /// The tabs that going back closes, however it was shown, and the tabs in each
    /// (`DockState::left_going_back`): `None` if the page it leaves stays open
    /// (`DockState::stays_going_back`). `close_left` closes one that lies over another.
    fn closed_going_back(&self, visit: DockStep) -> Option<Vec<(TabId, Vec<TabId>)>> {
        let closes = |page| self.closes_going_back(page);
        self.state.with(|state| {
            let leaves = !state.stays_going_back(visit) && closes(state.page_left(visit));
            leaves.then(|| state.left_going_back(visit, closes))
        })
    }

    /// Shows `tab` as one opened from `from`, or from the tab shown (`DockState::open`).
    fn open(&self, tab: TabId, from: Option<TabId>) {
        if !self.goes_back_to(tab, from) {
            self.edit(|state| open_in(state, tab, from));
        }
    }

    /// Has a stacked dock go back to `tab`, past the pages between, which stay open, if back leads
    /// there from the page shown, and that is `from` if given.
    fn goes_back_to(&self, tab: TabId, from: Option<TabId>) -> bool {
        let slide = self.state.with_untracked(DockState::stacked_leaf);
        let slide = self.slides.value().borrow().get(&slide).copied();
        let way = match slide.and_then(|slide| slide.try_get()) {
            Some(slide) => self.state.with_untracked(|state| {
                let shown = state.stacked_tab()?;
                // The other half shows it already.
                if state.stacked_tabs().contains(&tab) {
                    return None;
                }
                let here = from.is_none_or(|from| state.is_of(shown, from));
                Some((slide, state.way_back(tab).filter(|_| here)?))
            }),
            None => None,
        };
        let Some((slide, way)) = way else {
            return false;
        };
        self.edit(|state| state.shorten(&way));
        let back = self.state.with_untracked(DockState::back);
        let slides = back.is_some_and(|back| back.from == tab) && slides_back(slide);
        if !slides {
            self.show(tab);
            if let Some(back) = back {
                self.go_back_from(back);
            }
        }
        true
    }

    /// Reads the state `after` a drop, while there is one, or the one the dock is drawn as.
    fn read<T>(&self, after: Option<After>, ask: impl Fn(&DockState) -> T) -> Option<T> {
        match after {
            Some(after) => after.with(|after| after.as_deref().map(ask)),
            None => Some(self.drawn(ask)),
        }
    }

    /// The places above the page that is `shown`, from the outermost: what its owner says they are,
    /// or the pages it lies over.
    fn places(
        &self,
        after: Option<After>,
        shown: impl Fn(&DockState) -> Option<TabId>,
    ) -> Vec<DockPathPlace> {
        let read = self.read(after, |state| {
            let tab = shown(state)?;
            let beneath = state.pages_beneath(tab).into_iter();
            let beneath: Vec<TabId> = beneath.map(|page| state.page_named(page)).collect();
            Some((state.page_named(tab), beneath))
        });
        let Some((page, beneath)) = read.flatten() else {
            return Vec::new();
        };
        let declared = self.path.call(page);
        if !declared.is_empty() {
            return declared;
        }
        let place = |page| DockPathPlace {
            title: self.title(page),
            icon: self.icon(page),
        };
        beneath.into_iter().map(place).collect()
    }

    /// Goes from the page of `tab` to that one of its `places`: a page beneath it uncovers, and
    /// those over it close (`close_left`).
    fn go_to_place(&self, tab: TabId, place: usize) {
        let page = self.state.with_untracked(|state| state.page_named(tab));
        if untrack(|| self.path.call(page)).get(place).is_some() {
            self.on_path.call((page, place));
            return;
        }
        let beneath = self.state.with_untracked(|state| state.pages_beneath(tab));
        let Some(beneath) = beneath.get(place).copied() else {
            return;
        };
        if !self.goes_back_to(beneath, None) {
            self.show(beneath);
            self.give_keyboard(beneath);
        }
    }

    /// The name of the page `step` goes back to.
    fn named_back(&self, step: Option<DockStep>) -> Option<String> {
        let page = step.map(|step| self.state.with(|state| state.page_named(step.from)));
        page.map(|page| self.title(page))
    }

    /// Goes back in a pane that shows the page `step` goes from over another.
    fn go_back_in_pane(&self, step: DockStep) {
        let closed = untrack(|| self.closed_going_back(step));
        self.edit(|state| state.go_back_by(step, closed.is_some()));
        self.close_behind(closed);
        self.give_keyboard(step.from);
    }

    fn close_behind(&self, closed: Option<Vec<(TabId, Vec<TabId>)>>) {
        for (closed, _) in closed.into_iter().flatten() {
            self.close_tab(closed);
        }
    }

    /// Has each page over another closed as what lies beneath it comes to be shown, however that
    /// came about, as nothing lists it any more: its owner closes it, however late, and one that
    /// going back leaves open, as its owner may say only then, is a tab of its own from then on.
    fn close_left(&self) {
        let dock = *self;
        let left = create_memo(move || {
            let left = dock.state.with(DockState::left_pages).into_iter();
            left.filter(|page| dock.back_closes.call(*page).is_some())
                .map(|page| (page, dock.closes_going_back(page)))
                .collect::<Vec<_>>()
        });
        create_effect_on(
            move || left.get(),
            move |left, before| {
                let known = |left: &(TabId, bool)| before.is_some_and(|held| held.contains(left));
                for (page, closes) in left.iter().rev().filter(|left| !known(left)) {
                    match closes {
                        true => dock.close_tab(*page),
                        false => dock.edit(|state| state.stand_beside(*page)),
                    }
                }
            },
        );
    }

    /// Where back goes from the page that has the focus (`DockState::back_from`).
    fn back(&self) -> Option<DockStep> {
        let mode = self.mode.get();
        self.state.with(|state| match mode {
            DockMode::Stacked => state.back(),
            DockMode::Compact | DockMode::Tiled => state.back_from(self.focused_tab(state)?, mode),
        })
    }

    /// Goes there. Whether there is anywhere to go.
    fn go_back(&self) -> bool {
        if self.mode.get_untracked() == DockMode::Stacked {
            let leaf = self.state.with_untracked(DockState::stacked_leaf);
            let slide = self.slides.value().borrow().get(&leaf).copied();
            return slide
                .and_then(|slide| slide.try_get())
                .is_some_and(|slide| slide.go_back());
        }
        let step = untrack(|| self.back());
        step.map(|step| self.go_back_in_pane(step)).is_some()
    }

    /// Where the mouse's back button over `leaf` goes back to. Nowhere from a page that going back
    /// leaves open: one such as a program's window takes the button itself.
    fn back_over(&self, leaf: LeafId) -> Option<DockStep> {
        let mode = self.mode.get();
        let step = self.state.with(|state| match mode == DockMode::Stacked {
            true => state.back_in(leaf),
            false => state.back_in_pane(leaf, mode),
        })?;
        let page = self.state.with(|state| state.page_left(step));
        (self.back_closes.call(page) != Some(false)).then_some(step)
    }

    /// Hears the mouse's back button over `leaf` (`goes_back_claims`).
    fn back_pressed(&self, leaf: LeafId, input: PointerInput) -> bool {
        if input.button != Some(PointerButton::Back) || input.stage != PointerStage::Down {
            return false;
        }
        let Some(step) = untrack(|| self.back_over(leaf)) else {
            return false;
        };
        match self.mode.get_untracked() {
            DockMode::Stacked => {
                self.edit(|state| state.focus(leaf));
                self.go_back();
            }
            DockMode::Compact | DockMode::Tiled => self.go_back_in_pane(step),
        }
        true
    }

    /// From the page `leaf` shows, or in the row drawn for a drop the one it would show `after`
    /// that.
    fn back_handle(&self, leaf: LeafId, after: Option<After>) -> DockBackHandle {
        let dock = *self;
        DockBackHandle {
            back: create_memo(move || {
                let mode = dock.mode.get();
                let page = dock.read(after, |state| {
                    Some(state.page_named(state.back_in_pane(leaf, mode)?.from))
                });
                page.flatten().map(|page| dock.title(page))
            }),
            go_back: Callback::new(move |()| {
                let mode = dock.mode.get_untracked();
                let step = (dock.state).with_untracked(|state| state.back_in_pane(leaf, mode));
                if let Some(step) = step {
                    dock.go_back_in_pane(step);
                }
            }),
        }
    }

    /// Of the page `leaf` shows, as `back_handle` takes it, in the row of `length`.
    fn path_handle(&self, leaf: LeafId, after: Option<After>, length: RowLength) -> DockPathHandle {
        let dock = *self;
        DockPathHandle {
            spare: length.spare(),
            test_prefix: create_memo(move || match after {
                Some(_) => "dock.drop.place".to_owned(),
                None => format!("{}.place", dock.pane_test_id("dock", leaf)),
            }),
            places: Func::new(move |()| dock.places(after, |state| state.document_in(leaf))),
            go_to: Callback::new(move |place| {
                if let Some(tab) = dock.state.with_untracked(|state| state.document_in(leaf)) {
                    dock.go_to_place(tab, place);
                }
            }),
        }
    }

    /// Goes back as `visit` says, which a press may have done already by showing another page: that
    /// one then stays, and what going back closes closes all the same.
    fn go_back_from(&self, visit: DockStep) {
        if !self.state.with_untracked(|state| state.contains(visit.to)) {
            return;
        }
        let closed = untrack(|| self.closed_going_back(visit));
        self.edit(|state| {
            if state.stacked_tab() != Some(visit.to) && state.stacked_tabs().contains(&visit.to) {
                state.show(visit.to);
            }
            if state.back() == Some(visit) {
                state.go_back(closed.is_some());
            } else if closed.is_some() {
                state.uncover_for(visit);
            } else {
                state.forget_opener(visit);
            }
        });
        self.close_behind(closed);
    }

    /// Names closing an entry of `leaf`: a tab, or a document of the tab the pane is in.
    fn close_label(&self, leaf: LeafId) -> &'static str {
        let group = (self.state).with_untracked(|state| state.document_group_of(leaf));
        match group {
            Some(_) => "Close document",
            None => "Close tab",
        }
    }

    /// The tab of `entry` whose name its title is, if that may be edited in it.
    fn named_in(&self, entry: Entry) -> Option<TabId> {
        let [document] = self.documents(entry)[..] else {
            return None;
        };
        let tab = self.document_tab(document)?;
        self.may_rename.call(tab).then_some(tab)
    }

    /// Has the name of `entry` edited in its tab, where that shows more than its icon.
    fn name_in(&self, entry: Entry, icons_only: Memo<bool>) -> bool {
        // A notice stands in the place of the name.
        let named = untrack(|| {
            let tab = self.named_in(entry).filter(|_| !icons_only.get());
            tab.is_some_and(|tab| self.notice(tab).is_none())
        });
        let naming = self.naming;
        if named {
            // The press that asks for it gives the keyboard to what the tab shows, as any does.
            after_input(move || {
                if naming.is_alive() {
                    naming.set(Some(entry));
                }
            });
        }
        named
    }

    /// Ends the edit of the name of `entry`, called `title`.
    fn named(&self, entry: Entry, title: &str, end: NameEnd) {
        let left = matches!(end, NameEnd::Left(_));
        self.naming.set(None);
        let tab = untrack(|| self.named_in(entry));
        if let Some((tab, name)) = tab.zip(end.renames(title)) {
            self.on_rename.call((tab, name));
        }
        let shown = self.state.with_untracked(|state| state.shown_tab(entry));
        if let Some(shown) = shown.filter(|_| !left) {
            self.give_keyboard(shown);
        }
    }

    /// The document `tab` is of, if another may be added beside it.
    fn adds_beside(&self, tab: TabId) -> Option<TabId> {
        let shown = self
            .state
            .with(|state| state.documents_of(Entry::Tab(tab)).shown());
        let document = self.document_tab(shown)?;
        self.adds.call(document).then_some(document)
    }

    /// Whether `close_entry` closes every document of the entry.
    fn entry_closable(&self, entry: Entry) -> bool {
        let pages = self.pages(entry);
        !pages.is_empty() && pages.iter().all(|page| self.closable.call(*page))
    }

    fn close_entry(&self, entry: Entry) {
        let pages = untrack(|| self.pages(entry));
        // Those gone back from were asked to close already.
        let left = self.state.with_untracked(|state| {
            let left = pages.iter().flat_map(|page| state.left_over(*page));
            left.filter(|page| !pages.contains(page))
                .collect::<Vec<_>>()
        });
        if !left.is_empty() {
            self.left_behind
                .update(|left_behind| left_behind.extend(left));
        }
        for page in pages {
            self.close_tab(page);
        }
    }

    /// What closing `entry` closes: each of its documents, with the pages beneath the one it shows.
    fn pages(&self, entry: Entry) -> Vec<TabId> {
        let mut pages = Vec::new();
        for document in self.documents(entry) {
            let shown = untrack(|| self.document_tab(document));
            pages.extend(shown);
            // As in `documents_in`, a tab of one page reads nothing.
            if let (Some(tab), Entry::Group(_)) = (shown, document) {
                pages.extend(self.state.with(|state| {
                    let beneath = state.pages_beneath(tab).into_iter().rev();
                    beneath
                        .map(|page| state.page_named(page))
                        .collect::<Vec<_>>()
                }));
            }
        }
        pages
    }

    fn float_entry(&self, entry: Entry) {
        self.edit(|state| {
            state.drop_entry(
                entry,
                DockDrop::Window {
                    pos: self.float_origin(),
                },
            )
        });
    }

    fn home(&self) -> WindowId {
        self.home.real().get_untracked().unwrap_or(WindowId::MAIN)
    }

    fn watch_home(&self) -> Memo<WindowId> {
        let home = self.home;
        create_memo(move || home.real().get().unwrap_or(WindowId::MAIN))
    }

    fn float_origin(&self) -> Pos2 {
        let origin = pos2(FLOAT_INSET.x, FLOAT_INSET.y);
        untrack(|| self.clamped_origin(Rect::from_min_size(origin, FLOATING_SIZE)))
    }

    fn drop_outside(&self, dragged: DockDragged) {
        if !self.opens.get_untracked() {
            return;
        }
        let target = DockDrop::Window {
            pos: self.float_origin(),
        };
        let before = self.state.with_untracked(DockState::windows);
        self.drop_carried(dragged, target);
        let opened: Vec<SurfaceId> = self
            .state
            .with_untracked(DockState::windows)
            .into_iter()
            .filter(|surface| !before.contains(surface))
            .collect();
        self.placements.update(|placements| {
            for surface in opened {
                placements.insert(surface, WindowPlacement::AtPointer);
            }
        });
    }

    fn placement(&self, surface: SurfaceId, parent: WindowId) -> WindowPlacement {
        if let Some(placement) = self
            .placements
            .with(|placements| placements.get(&surface).cloned())
        {
            return placement;
        }
        let placed = self
            .state
            .with(|state| state.window_placed(surface).map(str::to_owned));
        if let Some(placed) = placed {
            return WindowPlacement::Host(HostPlacement(placed));
        }
        let rect = self
            .state
            .with(|state| state.window_rect(surface))
            .unwrap_or(Rect::ZERO);
        WindowPlacement::Over {
            window: parent,
            at: self.rect.get().min + rect.min.to_vec2() - Vec2::splat(HANDLE_REACH),
        }
    }

    fn window_reported(&self, surface: SurfaceId, report: WindowReport) {
        match report {
            WindowReport::Resized { size, .. } => self.edit(|state| {
                if let Some(rect) = state.window_rect(surface) {
                    let inner = (size - Vec2::splat(HANDLE_REACH * 2.0)).max(Vec2::ZERO);
                    state.set_window_rect(surface, Rect::from_min_size(rect.min, inner));
                }
            }),
            WindowReport::Placed { placement, .. } => {
                self.placements.update(|placements| {
                    placements.remove(&surface);
                });
                self.edit(|state| state.set_window_placed(surface, placement.0));
            }
            WindowReport::Focused { focused: true, .. } => self.window_focused(surface),
            WindowReport::Scaled { .. }
            | WindowReport::Rastered { .. }
            | WindowReport::Moved { .. }
            | WindowReport::Focused { .. } => {}
            WindowReport::Closed(_) => {
                for tab in self.state.get_untracked().surface_tabs(surface) {
                    self.close_tab(tab);
                }
            }
        }
    }

    /// The host focused this window with nothing in it to give the focus back to: focus its pane and,
    /// unless the keyboard is already inside, hand it to the shown tab. So a tab floated into a window the
    /// host focuses on opening takes the keyboard with it, while the main window keeps its own focus for
    /// when it is focused again.
    fn window_focused(&self, surface: SurfaceId) {
        let frame = self
            .windows
            .value()
            .borrow()
            .get(&surface)
            .and_then(|frame| frame.try_get());
        if frame.is_none_or(|frame| frame.focus_is_within()) {
            return;
        }
        let leaf = self.state.with_untracked(|state| {
            self.focused_leaf(state)
                .filter(|leaf| state.surface_of(*leaf) == Some(surface))
                .or_else(|| state.leaves(surface).first().copied())
        });
        let Some(leaf) = leaf else {
            return;
        };
        if self.state.with_untracked(|state| self.focused_leaf(state)) != Some(leaf) {
            self.edit(|state| state.focus(leaf));
        }
        if let Some(tab) = self.state.with_untracked(|state| state.active_tab(leaf)) {
            self.give_keyboard(tab);
        }
    }

    /// Where its floating windows and bars are kept, in the dock's coordinates: the work area of
    /// each display (`DockHostLayout::set_displays`), or the dock itself for one given none.
    fn grounds(&self) -> Vec<Rect> {
        let dock = self.rect.get();
        let works = self.areas.with(|areas| {
            let works = areas.iter();
            works
                .map(|area| area.work.translate(-dock.min.to_vec2()))
                .collect::<Vec<_>>()
        });
        match works.is_empty() {
            true => vec![Rect::from_min_size(Pos2::ZERO, dock.size())],
            false => works,
        }
    }

    fn clamped_origin(&self, rect: Rect) -> Pos2 {
        let grounds = self.grounds();
        rect.grabbable(rect.size(), &grounds, ground_of(rect, &grounds))
    }

    fn cycle(&self, backwards: bool) {
        let state = self.state.get_untracked();
        let focused = untrack(|| self.focused_leaf(&state));
        let Some(leaf) = focused.map(|leaf| state.standing_leaf(leaf)) else {
            return;
        };
        let count = state.entries(leaf).len();
        if count < 2 {
            return;
        }
        let index = state.active_index(leaf);
        let next = match backwards {
            true => (index + count - 1) % count,
            false => (index + 1) % count,
        };
        if let Some(entry) = state.entries(leaf).get(next).copied() {
            self.hand_on(&state, leaf, |state| state.show_entry(entry));
        }
    }

    /// Walks the tabs beside the focused one, newest first, until its modifiers are let go
    /// (`DockState::walk_tabs`).
    fn walk(&self, backwards: bool) {
        let state = self.state.get_untracked();
        if let Some(leaf) = state.tab_leaf() {
            self.hand_on(&state, leaf, |state| state.walk_tabs(backwards));
        }
    }

    /// Makes `change`, which shows another entry than the one `leaf` does in `state`, moving the
    /// keyboard to it if that one held it. A pane switching between two tabs does so itself
    /// (`DockShownBody`), but a group shows a body built anew, which hands on nothing, and another
    /// pane showed what it does already.
    fn hand_on(&self, state: &DockState, leaf: LeafId, change: impl FnOnce(&mut DockState)) {
        let leaving = state.active_entry(leaf);
        let held = leaving.is_some_and(|entry| self.entry_holds_keyboard(state, entry));
        self.edit(change);
        let (shown, there) = self
            .state
            .with_untracked(|state| (state.focused_tab(), state.focused_leaf()));
        let itself = matches!(leaving, Some(Entry::Tab(_))) && there == Some(leaf);
        if held
            && !itself
            && let Some(tab) = shown
        {
            self.give_keyboard(tab);
        }
    }

    /// The focused pane and the entry it shows: for a joined editor's stage, the pane its group
    /// stands in and the group (`DockState::standing_leaf`), so Close tab and Split act on the
    /// document, as Next tab walks the documents.
    fn shown_entry(&self) -> Option<(LeafId, Entry)> {
        self.state.with(|state| {
            let leaf = state.standing_leaf(self.focused_leaf(state)?);
            Some((leaf, state.active_entry(leaf)?))
        })
    }

    fn split_shown(&self, side: Side) {
        if let Some((leaf, entry)) = untrack(|| self.shown_entry()) {
            self.edit(|state| state.drop_entry(entry, DockDrop::Split { leaf, side }));
        }
    }

    fn dragged_title(&self, dragged: DockDragged) -> String {
        match dragged {
            DockDragged::Entry(entry) | DockDragged::Lifted(entry) => self.entry_title(entry),
            DockDragged::Bar(_) => String::new(),
            DockDragged::Pane(leaf) => {
                let tabs = self.state.with(|state| state.entries(leaf).len());
                let shown = self.state.with(|state| state.active_entry(leaf));
                let title = shown.map(|entry| self.entry_title(entry));
                several(title.unwrap_or_default(), tabs)
            }
        }
    }

    fn close_leaf(&self, leaf: LeafId) {
        let entries = self.state.with_untracked(|state| state.entries(leaf));
        for entry in entries {
            self.close_entry(entry);
        }
    }

    fn bar_admits(&self, leaf: LeafId, dragged: DockDragged) -> bool {
        self.state.with_untracked(|state| {
            let target = DockDrop::Tab { leaf, index: 0 };
            match dragged {
                DockDragged::Entry(entry) | DockDragged::Lifted(entry) => {
                    !state.contains_leaf(entry, leaf) && state.admits(entry, target)
                }
                DockDragged::Pane(pane) => {
                    pane != leaf
                        && !state
                            .entries(pane)
                            .into_iter()
                            .any(|entry| state.contains_leaf(entry, leaf))
                        && state.admits_leaf(pane, target)
                }
                DockDragged::Bar(_) => false,
            }
        })
    }

    /// Whether `dragged` can go into the tab `onto` of `leaf`'s row: only into one of the top row.
    fn bar_takes_into(&self, leaf: LeafId, dragged: DockDragged, onto: Entry) -> bool {
        self.state.with_untracked(|state| {
            let target = DockDrop::Group { leaf, onto };
            let top = matches!(state.tree_of(leaf), Some(Tree::Surface(_)));
            top && match dragged {
                DockDragged::Entry(entry) | DockDragged::Lifted(entry) => {
                    state.admits(entry, target)
                }
                DockDragged::Pane(pane) => state.admits_leaf(pane, target),
                DockDragged::Bar(_) => false,
            }
        })
    }

    /// Counts one more part on its way somewhere for as long as it last told what this returns
    /// that it does.
    fn counts_moving(&self) -> impl Fn(bool) + Copy + use<> {
        let moving = self.moving;
        let counted = StoredCell::new(false);
        let count = move |moves: bool| {
            if counted.get() != moves && moving.is_alive() {
                counted.set(moves);
                moving.update(|moving| match moves {
                    true => *moving += 1,
                    false => *moving -= 1,
                });
            }
        };
        on_cleanup(move || count(false));
        count
    }

    /// Whether the board carries `dragged` of this dock; tracked.
    fn carries(&self, dragged: DockDragged) -> bool {
        drag_board().carries(&self.carry(dragged))
    }

    fn carry(&self, dragged: DockDragged) -> DockCarry {
        DockCarry {
            dock: self.id,
            dragged,
        }
    }

    fn move_into_bar(&self, leaf: LeafId, moved: ReorderMove<Entry, DockCarry>) {
        let dragged = moved.payload.dragged;
        let entries = self.state.with_untracked(|state| state.entries(leaf));
        let index = match dragged {
            DockDragged::Entry(entry) | DockDragged::Lifted(entry) => {
                bar_index(&entries, entry, moved.after)
            }
            _ => moved.after.map_or(Some(0), |after| {
                let at = entries.iter().position(|entry| *entry == after);
                at.map(|at| at + 1)
            }),
        };
        let index = index.unwrap_or(moved.index);
        self.drop_carried(dragged, DockDrop::Tab { leaf, index });
    }

    /// The splitter `split` of `tree`, or of the stacked dock's halves.
    fn splitter_of(&self, tree: Option<Tree>, split: SplitId) -> Option<DockSplitter> {
        let Some(tree) = tree else {
            return self.halves_layout()?.splitter(split);
        };
        let area = self.pane_rect(tree)?;
        let state = self.state.get_untracked();
        self.layout_tree(&state, tree, area).splitter(split)
    }
}

/// Has the page of `slide` go back; whether it slides.
fn slides_back(slide: BackSlideApi) -> bool {
    // The first may end the slide of the page before, and is then for the one that led to.
    slide.go_back() || slide.go_back()
}

fn sidebar_length(vertical: bool, width: Memo<f32>) -> Prop<Option<f32>> {
    match vertical {
        true => width.into_prop().map(Some),
        false => Prop::Static(None),
    }
}

fn middle_target(state: &DockState, leaf: LeafId) -> DockDrop {
    match state.active_entry(leaf) {
        Some(onto) => DockDrop::Group { leaf, onto },
        None => DockDrop::Tab { leaf, index: 0 },
    }
}

fn bar_index(entries: &[Entry], entry: Entry, after: Option<Entry>) -> Option<usize> {
    let from = entries.iter().position(|shown| *shown == entry);
    if after == Some(entry) {
        return from;
    }
    let at = match after {
        None => 0,
        Some(after) => {
            entries
                .iter()
                .filter(|shown| **shown != entry)
                .position(|shown| *shown == after)?
                + 1
        }
    };
    Some(match from {
        Some(from) if at > from => at + 1,
        _ => at,
    })
}

/// `title`, the one shown of `count`, as the name of them all: "Trip plan +2".
fn open_in(state: &mut DockState, tab: TabId, from: Option<TabId>) {
    match from {
        Some(from) => state.open_from(tab, from),
        None => state.open(tab),
    }
}

fn several(title: String, count: usize) -> String {
    match count {
        0 | 1 => title,
        _ => format!("{title} +{}", count - 1),
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Grip {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

const GRIPS: [(Grip, bool); 12] = [
    (Grip::Left, false),
    (Grip::Right, false),
    (Grip::Top, false),
    (Grip::Bottom, false),
    (Grip::TopLeft, false),
    (Grip::TopLeft, true),
    (Grip::TopRight, false),
    (Grip::TopRight, true),
    (Grip::BottomLeft, false),
    (Grip::BottomLeft, true),
    (Grip::BottomRight, false),
    (Grip::BottomRight, true),
];

impl Grip {
    fn cursor(self) -> CursorIcon {
        match self {
            Grip::Left | Grip::Right => CursorIcon::ResizeHorizontal,
            Grip::Top | Grip::Bottom => CursorIcon::ResizeVertical,
            Grip::TopLeft | Grip::BottomRight => CursorIcon::ResizeNwSe,
            Grip::TopRight | Grip::BottomLeft => CursorIcon::ResizeNeSw,
        }
    }

    fn rect(self, upright: bool, size: Vec2, border: f32) -> Rect {
        let (reach, corner) = (HANDLE_REACH + border, GRIP_CORNER);
        let far = pos2(size.x - reach, size.y - reach);
        let along = vec2(size.x - corner * 2.0, reach);
        let down = vec2(reach, size.y - corner * 2.0);
        let arm = match upright {
            true => vec2(reach, corner),
            false => vec2(corner, reach),
        };
        let right = size.x - arm.x;
        let bottom = size.y - arm.y;
        match self {
            Grip::Left => Rect::from_min_size(pos2(0.0, corner), down),
            Grip::Right => Rect::from_min_size(pos2(far.x, corner), down),
            Grip::Top => Rect::from_min_size(pos2(corner, 0.0), along),
            Grip::Bottom => Rect::from_min_size(pos2(corner, far.y), along),
            Grip::TopLeft => Rect::from_min_size(Pos2::ZERO, arm),
            Grip::TopRight => Rect::from_min_size(pos2(right, 0.0), arm),
            Grip::BottomLeft => Rect::from_min_size(pos2(0.0, bottom), arm),
            Grip::BottomRight => Rect::from_min_size(pos2(right, bottom), arm),
        }
    }

    fn of(edge: WindowEdge) -> Self {
        match edge {
            WindowEdge::Left => Grip::Left,
            WindowEdge::Right => Grip::Right,
            WindowEdge::Top => Grip::Top,
            WindowEdge::Bottom => Grip::Bottom,
            WindowEdge::TopLeft => Grip::TopLeft,
            WindowEdge::TopRight => Grip::TopRight,
            WindowEdge::BottomLeft => Grip::BottomLeft,
            WindowEdge::BottomRight => Grip::BottomRight,
        }
    }

    fn edge(self) -> WindowEdge {
        match self {
            Grip::Left => WindowEdge::Left,
            Grip::Right => WindowEdge::Right,
            Grip::Top => WindowEdge::Top,
            Grip::Bottom => WindowEdge::Bottom,
            Grip::TopLeft => WindowEdge::TopLeft,
            Grip::TopRight => WindowEdge::TopRight,
            Grip::BottomLeft => WindowEdge::BottomLeft,
            Grip::BottomRight => WindowEdge::BottomRight,
        }
    }

    fn resized(self, start: Rect, delta: Vec2) -> Rect {
        let mut min = start.min;
        let mut max = start.max;
        if matches!(self, Grip::Left | Grip::TopLeft | Grip::BottomLeft) {
            min.x = (min.x + delta.x).min(max.x - MIN_WINDOW_SIZE.x);
        }
        if matches!(self, Grip::Right | Grip::TopRight | Grip::BottomRight) {
            max.x = (max.x + delta.x).max(min.x + MIN_WINDOW_SIZE.x);
        }
        if matches!(self, Grip::Top | Grip::TopLeft | Grip::TopRight) {
            min.y = (min.y + delta.y).min(max.y - MIN_WINDOW_SIZE.y);
        }
        if matches!(self, Grip::Bottom | Grip::BottomLeft | Grip::BottomRight) {
            max.y = (max.y + delta.y).max(min.y + MIN_WINDOW_SIZE.y);
        }
        Rect::from_min_max(min, max)
    }
}

/// Whether `leaf` is in a floating window, a tab's or one of its own.
fn in_window(state: &DockState, leaf: LeafId) -> bool {
    let surface = state.surface_of(leaf);
    surface.is_some_and(|surface| state.window_rect(surface).is_some())
}

/// The edges of its surface that `leaf` lies along, in a group those of the page showing the group.
fn pane_edges(state: &DockState, leaf: LeafId) -> InsetSides {
    let around =
        match state.tree_of(leaf) {
            // A floating window of several panes has its title bar over all of them.
            Some(Tree::Surface(surface)) => InsetSides::ALL
                .top(state.window_rect(surface).is_none() || fills_window(state, leaf)),
            Some(Tree::Group(group)) => (state.holder(group))
                .map_or(InsetSides::NONE, |(holder, _)| body_edges(state, holder)),
            None => InsetSides::NONE,
        };
    (state.splits_around(leaf).into_iter()).fold(around, |at, (direction, second)| {
        match (direction, second) {
            (Direction::Horizontal, false) => at.right(false),
            (Direction::Horizontal, true) => at.left(false),
            (Direction::Vertical, false) => at.bottom(false),
            (Direction::Vertical, true) => at.top(false),
        }
    })
}

/// Those of them that the body of `leaf` lies along: not where the pane's own bar is between.
fn body_edges(state: &DockState, leaf: LeafId) -> InsetSides {
    let at = pane_edges(state, leaf);
    match (
        state.is_bare(leaf) || barless(state, leaf),
        state.is_vertical(leaf),
    ) {
        (true, _) => at,
        (false, true) => at.left(false),
        (false, false) => at.top(false),
    }
}

/// Whether `leaf` is all there is of a floating window, whose title bar is its own.
fn fills_window(state: &DockState, leaf: LeafId) -> bool {
    matches!(state.tree_of(leaf), Some(Tree::Surface(surface))
        if state.window_rect(surface).is_some() && state.splits_around(leaf).is_empty())
}

/// Whether the shown tab of `leaf` has the accent line of the focused pane.
fn lines_focus(state: &DockState, leaf: LeafId) -> bool {
    state.focused_bar() == Some(leaf)
}

/// Whether `leaf` shows no bar at all: it stands beside the others, or holds nothing and hides its bar
/// while it does.
fn barless(state: &DockState, leaf: LeafId) -> bool {
    if state.stands_beside(leaf) {
        return true;
    }
    let mut held = (state.entries(leaf).into_iter()).flat_map(|entry| state.standing_tabs(entry));
    held.next().is_none() && state.hides_empty_bar(leaf)
}

fn vacant_leaf(state: &DockState) -> LeafId {
    state
        .focused_leaf()
        .unwrap_or_else(|| state.leaves(state.main())[0])
}

pub(crate) struct DockConfig {
    pub(crate) api: ComponentRef<DockApi>,
    pub(crate) state: Binding<DockState>,
    pub(crate) on_close: Callback<TabId>,
    pub(crate) on_add: Callback<TabId>,
    pub(crate) on_rename: Callback<(TabId, String)>,
    pub(crate) on_open: Callback<TabId>,
    pub(crate) title: Func<TabId, String>,
    pub(crate) group_title: Func<GroupId, Option<String>>,
    pub(crate) hosts: Memo<Vec<TabId>>,
    pub(crate) icon: Func<TabId, Option<Glyph>>,
    pub(crate) picture: Func<TabId, Option<Image>>,
    pub(crate) unread: Func<TabId, u32>,
    pub(crate) notice: Func<TabId, Option<String>>,
    pub(crate) may_fullscreen: Func<TabId, bool>,
    pub(crate) may_hide: Func<TabId, bool>,
    pub(crate) closable: Func<TabId, bool>,
    pub(crate) adds: Func<TabId, bool>,
    pub(crate) may_rename: Func<TabId, bool>,
    pub(crate) back_closes: Func<TabId, Option<bool>>,
    pub(crate) path: Func<TabId, Vec<DockPathPlace>>,
    pub(crate) on_path: Callback<(TabId, usize)>,
    pub(crate) closed: Memo<Vec<DockDeclaredClosed>>,
    pub(crate) lifted: Memo<Vec<DockDeclaredLifted>>,
    pub(crate) menu: RenderFn<PopupHandle, NodeId>,
    pub(crate) stack_below: f32,
    pub(crate) beside_from: f32,
    pub(crate) short_below: f32,
    pub(crate) short_narrower_than: f32,
    pub(crate) mode: Signal<DockMode>,
    pub(crate) drag_modifier: Prop<Option<Modifiers>>,
    pub(crate) tab_keys: Prop<DockTabKeys>,
    pub(crate) splitter_thickness: f32,
    pub(crate) splitter_reach: f32,
    pub(crate) tab_spacing: f32,
    pub(crate) back_shade: Memo<Color>,
    pub(crate) page_edge: RenderFn<Beside, NodeId>,
    pub(crate) icon_sidebar_width: Memo<f32>,
    pub(crate) inset: Prop<f32>,
    pub(crate) tab: RenderFn<DockTabHandle, NodeId>,
    pub(crate) content: RenderFn<TabId, NodeId>,
    pub(crate) empty: RenderFn<LeafId, NodeId>,
    pub(crate) over: RenderFn<NodeId, NodeId>,
    pub(crate) fullscreen: Option<RenderFn<NodeId, NodeId>>,
    pub(crate) away: Option<RenderFn<DockAwayHandle, NodeId>>,
    pub(crate) loading: Option<RenderFn<DockCoverHandle, NodeId>>,
    pub(crate) chrome: Option<RenderFn<DockChromeHandle, NodeId>>,
    pub(crate) plate: Option<RenderFn<DockPlateHandle, NodeId>>,
    pub(crate) bar: Option<RenderFn<DockBarHandle, NodeId>>,
    pub(crate) splitter: Option<RenderFn<DockSplitterHandle, NodeId>>,
    pub(crate) strip: Option<RenderFn<DockStripHandle, NodeId>>,
    pub(crate) grip: Option<RenderFn<DockGripHandle, NodeId>>,
    pub(crate) preview: Option<RenderFn<DockPreviewHandle, NodeId>>,
    pub(crate) stack: Option<RenderFn<DockStackHandle, NodeId>>,
    pub(crate) switcher: Option<RenderFn<DockSwitcherHandle, NodeId>>,
    pub(crate) switch: Option<RenderFn<DockSwitchHandle, NodeId>>,
    pub(crate) dialogs: Memo<Vec<(TabId, TabId)>>,
    pub(crate) dialog: Func<TabId, Option<DialogParts>>,
    pub(crate) dialog_chrome: Option<RenderFn<DockDialogHandle, NodeId>>,
    pub(crate) dialog_sheet: Option<RenderFn<DockDialogSheetHandle, NodeId>>,
    pub(crate) curves: DockCurves,
    pub(crate) window_border: f32,
    pub(crate) bar_margin: f32,
    pub(crate) covers: Signal<BarCovers>,
    /// Set to the carried bar and the place it is shown in.
    pub(crate) shown_bar: Signal<Option<(TabId, DockBarPlacement)>>,
    pub(crate) attention: Signal<(u64, Option<TabId>)>,
    pub(crate) reveal: reveal::BandReveal,
    pub(crate) area: Signal<Rect>,
    pub(crate) displays: Signal<Vec<DockDisplay>>,
    pub(crate) works: Signal<HashMap<usize, Rect>>,
    pub(crate) cramped: Signal<beside::Cramped>,
    pub(crate) areas: Memo<Vec<DockArea>>,
    pub(crate) holding_page: Signal<bool>,
    pub(crate) left_behind: Signal<Vec<TabId>>,
    pub(crate) lingering: Signal<Vec<TabId>>,
    pub(crate) bar_band: Option<RenderFn<DockBarBandHandle, NodeId>>,
    pub(crate) bars_lent: Option<BarsLent>,
    pub(crate) bar_beside: Func<TabId, bool>,
    pub(crate) tab_key: Func<TabId, Option<String>>,
}

#[component]
pub(crate) fn Dock(config: DockConfig) -> NodeId {
    let DockConfig {
        api,
        state,
        on_close,
        on_add,
        on_rename,
        on_open,
        title,
        group_title,
        hosts,
        icon,
        picture,
        notice,
        may_fullscreen,
        may_hide,
        unread,
        closable,
        adds,
        may_rename,
        back_closes,
        path,
        on_path,
        closed,
        lifted,
        menu,
        stack_below,
        beside_from,
        short_below,
        short_narrower_than,
        mode: published,
        drag_modifier,
        tab_keys,
        splitter_thickness,
        splitter_reach,
        tab_spacing,
        back_shade,
        page_edge,
        icon_sidebar_width,
        inset,
        tab,
        content,
        empty,
        over,
        fullscreen,
        away,
        loading,
        chrome,
        plate,
        bar,
        splitter,
        strip,
        grip,
        preview,
        stack,
        switcher,
        switch,
        dialogs,
        dialog,
        dialog_chrome,
        dialog_sheet,
        curves,
        window_border,
        bar_margin,
        bar_band,
        attention,
        covers,
        shown_bar,
        reveal,
        area: dock_rect_held,
        displays,
        works,
        cramped,
        areas,
        holding_page,
        left_behind,
        lingering,
        bars_lent,
        bar_beside,
        tab_key,
    } = config;
    let dock_rect = dock_rect_held.read_only();
    let moving = create_signal(0);
    let outer = create_signal(Vec2::ZERO);
    let mode = create_memo(move || {
        let size = outer.get();
        let short = size.y > 0.0 && size.y < short_below && size.x < short_narrower_than;
        let compact = size.x > 0.0 && (size.x < stack_below || short);
        if !compact {
            return DockMode::Tiled;
        }
        let staged = state.with(|state| {
            state.is_one_bare_pane() || state.stage_of(Tree::Surface(state.main())).is_some()
        });
        match staged {
            true => DockMode::Compact,
            false => DockMode::Stacked,
        }
    });
    let stacks = create_memo(move || mode.get() == DockMode::Stacked);
    create_effect(move || published.set(mode.get()));
    let dialog_focus = create_signal(None);
    let handed = create_signal(None);
    let given = create_signal((0, None));
    let forward = create_signal((0, None));
    let menus = create_signal(DockMenus::default());
    let openings = create_signal(DockOpenings::default());
    let id = NEXT_DOCK.with(|next| next.replace(next.get() + 1));
    let carried_bar = create_memo(move || {
        carrying::<DockCarry>()
            .into_iter()
            .filter(|carry| carry.dock == id)
            .find_map(|carry| match carry.dragged {
                DockDragged::Bar(bar) => Some(bar),
                _ => None,
            })
    });
    let names = create_memo(move || {
        displays.with(|displays| {
            let names = displays.iter().map(|display| display.name.clone());
            names.collect::<Vec<_>>()
        })
    });
    let further = create_memo(move || (1..names.with(Vec::len)).collect::<Vec<_>>());
    let dock_body = NodeRef::new();
    let edits = create_memo(move |last: Option<&u64>| {
        state.with(|_| ());
        last.map_or(0, |last| last + 1)
    });
    let landing = create_signal(None::<Landing>);
    let carried = create_memo(move || {
        carrying::<DockCarry>()
            .into_iter()
            .filter(|carry| carry.dock == id)
            .map(|carry| carry.dragged)
            .find(|dragged| !matches!(dragged, DockDragged::Bar(_)))
            .or_else(|| Some(landing.get()?.dragged()))
    });
    let dock = State {
        state,
        edits,
        carried,
        windows: store(RefCell::default()),
        dialog_layers: store(RefCell::default()),
        stacked: store(RefCell::default()),
        fullscreen_layer: NodeRef::new(),
        fullscreen_window: NodeRef::new(),
        panels: create_signal(HashMap::default()),
        panel_sizes: store(RefCell::default()),
        showing: store(RefCell::default()),
        hosts,
        shown: kept_shown().unwrap_or_else(|| create_memo(|| true)),
        handles: create_signal(HashMap::default()),
        asked_menu: create_signal(None),
        owner: store(owner_scope()),
        on_close,
        on_add,
        on_rename,
        on_open,
        id,
        place_now: create_signal(None),
        bar_place: create_signal(None),
        landing,
        title,
        group_title,
        icon,
        picture,
        unread,
        closable,
        adds,
        may_rename,
        naming: create_signal(None),
        back_closes,
        path,
        on_path,
        closed,
        lifted,
        menu,
        drag_modifier: create_memo(move || drag_modifier.get()),
        menus,
        openings,
        switching: create_signal(false),
        page_tops: create_signal(DockPageTops::default()),
        notice,
        may_fullscreen,
        may_hide,
        stack,
        switcher,
        switch,
        mode,
        dialogs,
        dialog,
        dialog_chrome: dialog_chrome
            .unwrap_or_else(|| RenderFn::new(|handle: DockDialogHandle| handle.body)),
        dialog_sheet,
        curves,
        window_border,
        dialog_frames: store(RefCell::default()),
        dialog_bodies: store(RefCell::default()),
        dialog_focus,
        handed,
        attention,
        given,
        forward,
        remembered: store(RefCell::default()),
        content_keyboard: StoredCell::new(None),
        awaiting: StoredCell::new(None),
        covered: store(RefCell::default()),
        keyboard_after_move: StoredCell::new(None),
        focused_windows: create_signal(Vec::new()),
        keyboard: use_window_keyboard(move || dock_body.try_get()),
        bar_panels: store(RefCell::default()),
        keeping: store(RefCell::default()),
        bar_bodies: create_signal(Vec::new()),
        bar_windows: store(RefCell::default()),
        bar_placements: create_signal(HashMap::default()),
        bar_beside,
        tab_key,
        relayed: create_signal(None),
        bar_margin,
        covers,
        reveal,
        displays,
        areas,
        names,
        works,
        cramped,
        beside_from,
        over,
        bars_lent,
        bar_band: bar_band
            .unwrap_or_else(|| RenderFn::new(|handle: DockBarBandHandle| handle.body)),
        lifting: Lifting::new(state, names, carried_bar, shown_bar),
        dragged_window: create_signal(None),
        dragged_splits: create_signal(Vec::new()),
        moving,
        holding_page,
        left_behind,
        lingering,
        slides: store(RefCell::default()),
        stack_pane: NodeRef::new(),
        stack_covers: create_signal(Sides::ZERO),
        in_motion: create_memo(move || moving.get() > 0),
        dragged_edits: store(RefCell::default()),
        thickness: splitter_thickness,
        reach: splitter_reach,
        tab_spacing,
        back_shade,
        page_edge,
        icon_sidebar_width,
        rect: dock_rect,
        outer: outer.read_only(),
        dock_body,
        dock_pane: NodeRef::new(),
        opens: opens_windows(),
        home: use_window().unwrap_or_else(WindowHandle::main),
        shown_in: create_signal(HashMap::default()),
        placements: create_signal(HashMap::default()),
        panes: store(RefCell::default()),
        bars: store(RefCell::default()),
        tab,
        content,
        empty,
        fullscreen: fullscreen.unwrap_or_else(|| {
            RenderFn::new(|body: NodeId| {
                view! {
                    <Frame>{body}</Frame>
                }
            })
        }),
        loading,
        away: away.unwrap_or_else(|| {
            RenderFn::new(|_| {
                view! {
                    <Frame />
                }
            })
        }),
        chrome: chrome.unwrap_or_else(|| RenderFn::new(|handle: DockChromeHandle| handle.content)),
        plate: plate.unwrap_or_else(|| RenderFn::new(|handle: DockPlateHandle| handle.body)),
        bar: bar.unwrap_or_else(|| {
            RenderFn::new(|handle| {
                view! {
                    <PlainBar handle />
                }
            })
        }),
        splitter: splitter.unwrap_or_else(|| {
            RenderFn::new(|_| {
                view! {
                    <Frame />
                }
            })
        }),
        strip: strip.unwrap_or_else(|| {
            RenderFn::new(move |handle: DockStripHandle| {
                let DockStripHandle {
                    direction,
                    tabs,
                    on_scroll,
                    ..
                } = handle;
                view! {
                    <Scroll direction on_change={on_scroll}>|_: ScrollHandle|
                        <ScrollViewport>{tabs}</ScrollViewport>
                    </Scroll>
                }
            })
        }),
        grip: grip.unwrap_or_else(|| {
            RenderFn::new(|_| {
                view! {
                    <Frame />
                }
            })
        }),
        preview: preview.unwrap_or_else(|| {
            RenderFn::new(|_| {
                view! {
                    <Frame />
                }
            })
        }),
    };
    create_effect_on(
        move || stacks.get(),
        move |&stacks, stacked| {
            if stacks && stacked == Some(&false) {
                dock.edit(DockState::keep_side_panes);
            }
        },
    );
    dock.bring_forward_when_shown();
    let carries = dock.counts_moving();
    let carrying = create_memo(move || dock.carried.get().is_some());
    create_effect_on(
        move || carrying.get(),
        move |&carrying, _| carries(carrying),
    );
    dock.forget_content_keyboard_when_taken();
    api.fill(DockApi(dock));
    dock.put_down_when_gone();
    let area = NodeRef::new();
    tab_actions(dock, tab_keys, area);
    dock.close_left();
    let held = create_memo(move || {
        let mut tabs = state.with(DockState::all_tabs);
        tabs.extend(hosts.get());
        let mut held: Vec<Held> = tabs.into_iter().map(Held::Panel).collect();
        held.extend(state.with(DockState::bars).into_iter().map(Held::Bar));
        held
    });
    // A tab whose dock joined this one shows as that dock's tabs, so its panel keeps running (read
    // from the state too, which drops the tab from the layout in the same change that joins its
    // group, before `hosts` may hear of it); so does every bar's, whose content may answer keys
    // while its band is hidden (Super bringing out an auto-hidden apps bar).
    let awake = create_memo(move || {
        let mut awake: Vec<Held> = hosts.get().into_iter().map(Held::Panel).collect();
        state.with(|state| {
            awake.extend(
                state
                    .joined_groups()
                    .into_iter()
                    .map(|(_, host)| Held::Panel(host)),
            );
        });
        awake.extend(state.with(DockState::bars).into_iter().map(Held::Bar));
        awake
    });
    let within = NodeRef::new();
    // A carried tool bar lands in a slot of a band, or floats (`State::bar_spec`).
    let bars = use_drop_site(
        Func::new(move |carry: DockCarry| {
            carry.dock == dock.id && matches!(carry.dragged, DockDragged::Bar(_))
        }),
        Func::new(move |carry: DockCarry| match carry.dragged {
            DockDragged::Bar(bar) => dock.bar_spec(bar, within),
            _ => beui_view::drag::floating(),
        }),
        Callback::new(move |(carry, place): (DockCarry, bars::BarPlace)| {
            if let DockDragged::Bar(bar) = carry.dragged {
                dock.commit_bar(bar, place);
            }
        }),
    );
    dock.lifting.over.set(Some(bars.over));
    let built = view! {
        <KeepAlive keep={held} awake={awake}>
            <WithinKeepAlive dock>
                <List @node_ref=&area spacing=0.0>
                    <ListItem grow=1.0>
                        <DockBarred dock holder={BarHolder::Display(0)}>
                            <Frame padding=inset>
                                <List @node_ref=&within spacing=0.0>
                                    <Show
                                        value={stacks}
                                        fallback={move || view! {
                                            <ListItem grow=1.0>
                                                <DockTiles dock />
                                            </ListItem>
                                        }}
                                    >
                                        <ListItem grow=1.0>
                                            <DockStack dock />
                                        </ListItem>
                                    </Show>
                                    <DockBarLifted dock />
                                </List>
                            </Frame>
                        </DockBarred>
                    </ListItem>
                    <ForEach value={further}>|display: usize| {
                        let dock = dock;
                        view! {
                            <DockDisplayBars dock display />
                        }
                    }</ForEach>
                    <DockFullscreenView dock={dock} />
                    <DockDialogs dock={dock} />
                    <DockSwitchView dock={dock} />
                    <AskedTabMenu dock={dock} />
                </List>
            </WithinKeepAlive>
        </KeepAlive>
    };
    report_size(built, outer);
    if let Some(body) = dock.dock_body.try_get() {
        create_effect(move || {
            if let Some(shown) = follow_window_rect(body) {
                dock_rect_held.set(shown);
            }
        });
    }
    built
}

#[component]
fn DockFullscreenView(dock: State) -> NodeId {
    let state = dock.state;
    let panel = create_memo(move || state.with(DockState::fullscreen));
    let open = create_memo(move || panel.with(Option::is_some));
    let area = create_memo(move || dock.fullscreen_area());
    let placement = create_memo(move || match area.get() {
        Some(_) => Placement::At,
        None => Placement::Fill,
    });
    let anchor =
        create_memo(move || OverlayAnchor::Point(area.get().map_or(Pos2::ZERO, |area| area.min)));
    let width = create_memo(move || area.get().map(|area| area.width()));
    let height = create_memo(move || area.get().map(|area| area.height()));
    let front = create_memo(move || dock.fullscreen_in_front());
    let body = dock.fullscreen.call(view! {
        <DockPanel dock tab={panel} />
    });
    let press = beui_components_unstyled::Press::new().on_press(move |_: PointerPress| {
        if let Some(tab) = dock.fullscreen_tab() {
            dock.show(tab);
            dock.release_dialog_focus();
        }
    });
    let face = view! {
        <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
            <Frame @test_id="dock.fullscreen" width=width height=height>{body}</Frame>
        </Interactive>
    };
    let hosted = opens_windows();
    let overlaid = create_memo(move || open.get() && !hosted.get());
    let windowed = create_memo(move || open.get() && hosted.get());
    let in_overlay = create_memo(move || (!hosted.get()).then_some(face));
    let in_window = create_memo(move || hosted.get().then_some(face));
    let parent = use_window().map_or(WindowId::MAIN, |window| window.id);
    let shown = create_memo(move || {
        area.get()
            .unwrap_or_else(|| Rect::from_min_size(Pos2::ZERO, dock.outer.get()))
    });
    let window_size = create_memo(move || shown.get().size());
    let window_placement = create_memo(move || WindowPlacement::Over {
        window: parent,
        at: shown.get().min,
    });
    let view = view! {
        <Overlays>
            <beui_components_unstyled::Overlay
                @node_ref={&dock.fullscreen_layer}
                anchor
                placement
                policy=LayerPolicy::Pass
                contains_focus=false
                open={overlaid}
            >
                <Portal node={in_overlay} />
            </beui_components_unstyled::Overlay>
            <Window
                @node_ref={&dock.fullscreen_window}
                id={None}
                size={window_size}
                placement={window_placement}
                open={windowed}
                fullscreen=true
                on_report={move |report: WindowReport| {
                    if let WindowReport::Focused { focused: true, .. } = report
                        && let Some(tab) = dock.fullscreen_tab()
                    {
                        dock.show(tab);
                    }
                }}
            >|_: WindowHandle|
                <Portal node={in_window} />
            </Window>
        </Overlays>
    };
    create_effect(move || {
        if !windowed.get() || !untrack(|| front.get()) {
            return;
        }
        if let Some(tab) = untrack(|| dock.fullscreen_tab()) {
            untrack(|| dock.give_keyboard(tab));
        }
    });
    let layers = [dock.fullscreen_layer, dock.fullscreen_window];
    create_effect(move || {
        let shown = overlaid.get() || windowed.get();
        if !(shown && front.get()) {
            return;
        }
        for layer in layers.iter().filter_map(NodeRef::try_get) {
            untrack(|| layer.raise_overlay());
        }
    });
    view
}

#[component]
fn DockStack(dock: State) -> NodeId {
    let state = dock.state;
    let stacked = create_memo(move || state.with(DockState::stacked_tab));
    let switching = dock.switching;
    on_cleanup(move || switching.set(false));
    let switcher = dock
        .switcher
        .map(|switcher| switcher.call(switcher_handle(dock, stacked, switching)));
    view! {
        <Layers>
            <DockHalvesView dock switching />
            {switcher}
        </Layers>
    }
}

/// The page of a stacked dock in `leaf`, one of its halves or `LeafId::STACK`, under its bar.
#[component]
fn DockStackPageView(
    dock: State,
    leaf: LeafId,
    let_go: Memo<Option<halves::LetGo>>,
    switching: Signal<bool>,
) -> NodeId {
    let state = dock.state;
    let stacked = create_memo(move || state.with(|state| state.stacked_in(leaf)));
    let slide_api = ComponentRef::new();
    let slides = dock.slides;
    slides.value().borrow_mut().insert(leaf, slide_api);
    on_cleanup(move || {
        slides.try_with(|slides| slides.borrow_mut().remove(&leaf));
    });
    let Arriving {
        covered,
        late,
        slid: arrived,
    } = arriving(dock, leaf, stacked, slide_api);
    let staged = create_memo(move || {
        let tab = stacked.get()?;
        state.with(|state| state.compact_tree_of(tab))
    });
    let shown = create_memo(move || match staged.get() {
        Some(tree) => state.with(|state| state.stage_tab(tree)).or(stacked.get()),
        None => stacked.get(),
    });
    let owners = create_memo(move || {
        let tab = stacked.get();
        dock.once_let_go(let_go, leaf, |state, _| {
            tab.map_or_else(Vec::new, |tab| owners_beneath(state, tab))
        })
    });
    let away = create_memo(move || state.with(DockState::fullscreen));
    let panel = create_signal(None);
    let given = StoredCell::new(None);
    create_effect_on(
        move || {
            shown
                .get()
                .filter(|tab| away.get() != Some(*tab) && staged.with(Option::is_none))
        },
        move |&tab, previous| {
            let left = previous
                .copied()
                .flatten()
                .filter(|left| Some(*left) != tab);
            let held = left.is_some_and(|left| dock.remember_focus(left));
            let moved = dock.takes_after_move(tab);
            given.set(tab.filter(|_| held || moved));
            panel.set(tab);
        },
    );
    let occupied = create_memo(move || shown.with(Option::is_some));
    let back = create_memo(move || {
        let tab = stacked.get();
        dock.once_let_go(let_go, leaf, |state, _| {
            tab.and_then(|tab| dock.named_back(state.back_beside(tab)))
        })
    });
    // What the page sliding away goes back from. Its slide is over once another page is shown.
    let leaving = create_signal(None::<DockStep>);
    let sliding = create_memo(move || {
        state.with(|state| {
            state.back_in(leaf).is_some_and(|back| {
                leaving.get().is_none_or(|leaving| {
                    back.from == leaving.from && state.is_of(back.to, leaving.to)
                })
            })
        })
    });
    let document_beside = move |state: &DockState, (tab, side): (TabId, Beside)| {
        let documents = state.documents_in(leaf, tab);
        state.shown_tab(documents.beside(side == Beside::After)?)
    };
    let beside_of = move |side: Beside| {
        let tab = stacked.get_untracked()?;
        state.with_untracked(|state| document_beside(state, (tab, side)))
    };
    let adds_beside = move || untrack(|| dock.adds_beside(stacked.get()?));
    // The page a swipe leaves and the side it goes to, whose document may give its tab for the dock
    // it joins with on the way.
    let swiping = create_signal(None::<(TabId, Beside)>);
    let beside = create_memo(move || {
        let swiping = swiping.get()?;
        state.with(|state| document_beside(state, swiping))
    });
    let swiped_from = StoredCell::new(None);
    create_effect(move || {
        if stacked.get() != swiped_from.get()
            && let Some(slide) = slide_api.try_get()
        {
            slide.stop_swipe();
        }
    });
    let swipe = Callback::new(move |gesture: DragGesture| {
        if gesture.started {
            let alone = [Beside::Before, Beside::After].map(beside_of) == [None, None];
            if alone && adds_beside().is_none() {
                swiped_from.set(None);
                return;
            }
            close_keyboard();
        } else if swiped_from.get().is_none() {
            return;
        }
        slide_api.get().swipe(gesture);
        swiped_from.set(stacked.get_untracked());
    });
    let slid = create_signal(None::<PageMove>);
    let moving = create_memo(move || {
        slid.get()
            .filter(|slid| slid.to == MovesTo::Back || beside.with(Option::is_some))
    });
    let cover = create_memo(move || moving.get().map_or(1.0, |moving| moving.cover));
    let whole_from = create_signal(0.0);
    // At rest the menu comes by itself, on a page that slid in without it. One whose dock starts
    // with it is not on its way: its window may wait for all of it before it shows any.
    let slid_in = StoredCell::new(false);
    let came = create_signal(1.0);
    let ease = dock.curves.ease;
    let coming = create_animation(
        move |frame| {
            let progress = tween(frame.elapsed.as_secs_f32(), MENU_SECONDS, ease);
            came.set(progress);
            progress < 1.0
        },
        move || came.set(1.0),
    );
    create_effect_on(
        move || (covered.get(), slid.with(Option::is_some)),
        move |&(covered, slides), before| {
            let whole = !covered && before.is_some_and(|&(covered, _)| covered);
            match (whole, slides) {
                (true, true) => whole_from.set(cover.get_untracked()),
                (false, true) if !covered => {}
                _ => whole_from.set(0.0),
            }
            if whole && !slides && slid_in.get() {
                came.set(0.0);
                coming.stop();
                coming.start();
            }
            slid_in.set(covered && (slides || slid_in.get()));
        },
    );
    let offered = create_memo(move || {
        let from = whole_from.get();
        let slid = match from < 1.0 {
            true => ((cover.get() - from) / (1.0 - from)).clamp(0.0, 1.0),
            false => 1.0,
        };
        slid * came.get()
    });
    let marks = create_memo(move || {
        let tab = shown.get()?;
        dock.once_let_go(let_go, leaf, |state, leaf| marks_of(state, leaf, tab))
    });
    let bar = dock.stack.map(|stack| {
        stack.call(DockStackHandle {
            test_prefix: create_memo(move || state.with(|state| halves::test_prefix(state, leaf))),
            page: stack_page(dock, shown, covered, back, marks),
            beneath: create_memo(move || {
                let back = leaving.get().map(|visit| visit.from);
                back.or(beside.get())
            }),
            beneath_page: Func::new(move |tab| match beside.with_untracked(Option::is_some) {
                true => page_switched_to(dock, leaf, tab),
                false => page_back_at(dock, leaf, tab),
            }),
            moving,
            offered,
            swipe,
            back: Callback::new(move |()| {
                slides_back(slide_api.get());
            }),
            open_switcher: Callback::new(move |()| {
                dock.focus_half(leaf);
                switching.set(true);
            }),
            switching: switching.read_only(),
        })
    });
    let barred = create_memo(move || bar.is_some() && occupied.get());
    let bar_size = create_signal(Vec2::ZERO);
    if let Some(bar) = bar {
        report_size(bar, bar_size);
    }
    let covers = create_memo(move || match barred.get() {
        true => Sides::ZERO.top(bar_size.get().y),
        false => Sides::ZERO,
    });
    give_keyboard_once_shown(dock, panel, given);
    // The page that back leads to is opened beneath the one shown, once that one opened, however
    // the dock came to show it: a page kept (`DockState::all_tabs`) then stays open, unseen, so going
    // back shows it at once.
    let ahead = create_memo(move || {
        let tab = state.with(|state| state.back_in(leaf))?.from;
        let kept = state.with(|state| state.all_tabs().contains(&tab));
        (kept && !covered.get() && leaving.with(Option::is_none) && dock.unopened(tab))
            .then_some(tab)
    });
    let moves = dock.counts_moving();
    let holding = dock.holding_page;
    on_cleanup(move || {
        if holding.is_alive() {
            holding.set(false);
        }
    });
    let page_covered = dock.provide_covered((leaf != LeafId::STACK).then_some(leaf), covered);
    // Once a swipe is let go, back is the page's it goes to, though that is shown only as it arrives.
    let takes_back = create_memo(
        move || match beside.get().filter(|_| !dock.holding_page.get()) {
            Some(to) => state.with(|state| {
                let mut after = state.clone();
                after.show(to);
                after.back_in(leaf).is_some()
            }),
            None => sliding.get(),
        },
    );
    let slide = view! {
        <BackSlide
            enabled={takes_back}
            api=slide_api
            behind={move |cover: ReadSignal<f32>| {
                let dock = dock;
                leaving.set(state.with_untracked(|state| state.back_in(leaf)));
                on_cleanup(move || leaving.set(None));
                view! {
                    <Layers>
                        <BackPreview dock leaf />
                        <Frame
                            takes_insets={InsetSides::ALL}
                            fill={move || dock.back_shade.get().scale_alpha(cover.get())}
                        />
                    </Layers>
                }
            }}
            edge={move |side: Beside| dock.page_edge.call(side)}
            on_back={move || match leaving.get_untracked().filter(|_| !sliding.get_untracked()) {
                Some(visit) => dock.go_back_from(visit),
                None => {
                    if let Some(visit) = state.with_untracked(|state| state.back_in(leaf)) {
                        dock.go_back_from(visit);
                    }
                }
            }}
            on_hold={move |holds| holding.set(holds)}
            on_slide={move |moving: Option<PageMove>| {
                moves(moving.is_some());
                slid.set(moving);
            }}
            has_beside={Func::new(move |side| beside_of(side).is_some())}
            beside={move |side: Beside| {
                let swipes = stacked.get_untracked().map(|tab| (tab, side));
                swiping.set(swipes);
                // The next swipe's page may be built before this one goes.
                on_cleanup(move || {
                    if swiping.get_untracked() == swipes {
                        swiping.set(None);
                    }
                });
                view! {
                    <Layers>
                        <Dynamic value={beside} fallback=()>
                            |to: TabId| <PageBeside dock leaf tab=to />
                        </Dynamic>
                    </Layers>
                }
            }}
            on_past={move |side: Beside| {
                if let Some(beside) = adds_beside().filter(|_| side == Beside::After) {
                    dock.focus_half(leaf);
                    dock.on_add.call(beside);
                }
            }}
            on_beside={move |_: Beside| {
                if let Some(tab) = beside.get_untracked() {
                    arrived.set(Some(state.with_untracked(|state| state.standing_in(tab))));
                    dock.show(tab);
                }
            }}
        >
            <Layers>
                <Frame inert={covered}>
                    <DockStackBody dock shown staged owners panel={panel.read_only()} />
                </Frame>
                <Show value={covered}>
                    <Layers>
                        {dock
                        .loading
                        .map(|loading| loading.call(DockCoverHandle::Shown {
                            late,
                            moving: create_memo(move || slid.with(Option::is_some)),
                        }))}
                        <Unpressable />
                    </Layers>
                </Show>
            </Layers>
        </BackSlide>
    };
    dock.keep_keyboard_from(
        page_covered,
        move || {
            let page = shown.get();
            page.map_or_else(Vec::new, |tab| dock.page_tabs(tab))
        },
        Vec::new,
    );
    let page = view! {
        <Layers>
            <Frame raised=true>
                <List spacing=0.0>
                    <Show value={barred}>
                        <Portal node={bar} />
                    </Show>
                </List>
            </Frame>
            <Frame padding={covers}>
                <Layers>
                    <Dynamic value={ahead} fallback=()>|_: TabId| {
                        let dock = dock;
                        view! {
                            <Frame inert=true>
                                <BackPreview dock leaf />
                            </Frame>
                        }
                    }</Dynamic>
                    {slide}
                </Layers>
            </Frame>
        </Layers>
    };
    view! {
        <Interactive
            touch_target=false
            claims={goes_back_claims(dock, leaf)}
            on_pointer={move |input: PointerInput| dock.back_pressed(leaf, input)}
        >
            {page}
        </Interactive>
    }
}

#[component]
fn BackPreview(dock: State, leaf: LeafId) -> NodeId {
    let state = dock.state;
    let Some(visit) = state.with_untracked(|state| state.back_in(leaf)) else {
        return view! {
            <Frame />
        };
    };
    view! {
        <PagePreview dock leaf tab={visit.from} />
    }
}

/// The page of `tab` as a swipe brings it, named where it is not open yet.
#[component]
fn PageBeside(dock: State, leaf: LeafId, tab: TabId) -> NodeId {
    let covered = create_memo(move || !dock.whole(tab));
    let page = page_switched_to(dock, leaf, tab);
    view! {
        <Layers>
            <PagePreview dock leaf tab />
            <Show value={covered}>
                <Layers>
                    {dock
                    .loading
                    .map(|loading| loading.call(DockCoverHandle::Beside(page)))}
                </Layers>
            </Show>
        </Layers>
    }
}

/// The page of `shown` as a move shows it before it is gone to.
#[component]
fn PagePreview(dock: State, leaf: LeafId, tab: TabId) -> NodeId {
    let state = dock.state;
    untrack(|| dock.linger(dock.page_tabs(tab)));
    let staged = create_memo(move || state.with(|state| state.compact_tree_of(tab)));
    let shown = create_memo(move || Some(tab));
    // A bar around both pages stays with the one shown.
    let owners = create_memo(move || {
        state.with(|state| {
            let shown = state.stacked_in(leaf);
            let shown = shown.map_or_else(Vec::new, |shown| state.page_owners(shown));
            let mut owners = state.page_owners(tab);
            owners.retain(|owner| !shown.contains(owner));
            owners
        })
    });
    view! {
        <DockStackBody dock shown staged owners panel=shown />
    }
}

fn marks_of(state: &DockState, leaf: LeafId, tab: TabId) -> Option<DockMarks> {
    let TabDocuments { tab, documents, at } = state.documents_in(leaf, tab);
    let count = documents.len();
    (count > 1).then_some(DockMarks { tab, count, at })
}

/// What the bar holds of the page of `tab` once it was switched to.
fn page_switched_to(dock: State, leaf: LeafId, tab: TabId) -> DockStackPage {
    let mut after = dock.state.get_untracked();
    after.show(tab);
    let state = dock.state;
    let marks = create_memo(move || state.with(|state| marks_of(state, leaf, tab)));
    page_once(dock, tab, after.back_in(leaf), marks)
}

/// What the bar holds of the page of `tab` once back went there.
fn page_back_at(dock: State, leaf: LeafId, tab: TabId) -> DockStackPage {
    let mut after = dock.state.get_untracked();
    if let Some(visit) = after.back_in(leaf) {
        if after.stacked_tab() != Some(visit.to) {
            after.show(visit.to);
        }
        let closed = untrack(|| dock.closed_going_back(visit));
        after.go_back(closed.is_some());
        for tab in closed.into_iter().flatten().flat_map(|(_, tabs)| tabs) {
            after.close(tab);
        }
    }
    let leaf = after.stacked_leaf();
    let marks = marks_of(&after, leaf, tab);
    let marks = create_memo(move || marks);
    page_once(dock, tab, after.back_in(leaf), marks)
}

fn page_once(
    dock: State,
    tab: TabId,
    back: Option<DockStep>,
    marks: Memo<Option<DockMarks>>,
) -> DockStackPage {
    stack_page(
        dock,
        create_memo(move || Some(tab)),
        create_memo(|| false),
        create_memo(move || dock.named_back(back)),
        marks,
    )
}

/// The tabs whose bars are around the page of `tab` alone, not around the one beside it too.
fn owners_beneath(state: &DockState, tab: TabId) -> Vec<TabId> {
    let around = state.owners_of_both();
    let mut owners = state.page_owners(tab);
    owners.retain(|owner| !around.contains(owner));
    owners
}

/// What a page of the stack shows under its bar, `panel` where it is one tab alone.
#[component]
fn DockStackBody(
    dock: State,
    shown: Memo<Option<TabId>>,
    staged: Memo<Option<Tree>>,
    owners: Memo<Vec<TabId>>,
    panel: Prop<Option<TabId>>,
) -> NodeId {
    let state = dock.state;
    let vacant = create_memo(move || shown.with(Option::is_none));
    let occupied = create_memo(move || shown.with(Option::is_some));
    let panel = panel.memo();
    let gone = dock.away_from(shown);
    let left = create_memo(move || gone.with(Option::is_some) && staged.with(Option::is_none));
    let here = create_memo(move || {
        occupied.get() && gone.with(Option::is_none) && staged.with(Option::is_none)
    });
    view! {
        <List spacing=0.0>
            <Show value={vacant}>
                <ListItem grow=1.0>
                    <EmptyPane dock leaf={state.with_untracked(vacant_leaf)} />
                </ListItem>
            </Show>
            <Show value={here}>
                <ListItem grow=1.0>
                    <DockBarred dock holder={BarHolder::Tabs(owners)}>
                        <fluid::DockHeldSize dock tab={panel}>
                            <DockPanel dock tab={panel} />
                        </fluid::DockHeldSize>
                    </DockBarred>
                </ListItem>
            </Show>
            <Show value={left}>
                <ListItem grow=1.0>
                    <DockAway dock gone />
                </ListItem>
            </Show>
            <Dynamic value={staged} fallback=()>|tree: Tree| {
                let dock = dock;
                view! {
                    <ListItem grow=1.0>
                        <DockBarred dock holder={BarHolder::Tabs(owners)}>
                            <DockCompactView dock tree />
                        </DockBarred>
                    </ListItem>
                }
            }</Dynamic>
        </List>
    }
}

fn stack_page(
    dock: State,
    shown: Memo<Option<TabId>>,
    covered: Memo<bool>,
    back: Memo<Option<String>>,
    marks: Memo<Option<DockMarks>>,
) -> DockStackPage {
    // A joined editor's stage stands in for the tab its dock took the place of: the bar names the
    // document, not the editor's stage tab. Its menu stays the stage's own, deliberately: what
    // the stage offers (its editor's actions) is what the bar holds.
    let standing = create_memo(move || shown.get().map(|tab| dock.standing(tab)));
    let title = create_memo(move || {
        standing
            .get()
            .map(|tab| dock.title(tab))
            .unwrap_or_default()
    });
    let notice = create_memo(move || standing.get().and_then(|tab| dock.notice(tab)));
    let icon = create_memo(move || standing.get().map(|tab| dock.icon(tab)).unwrap_or_default());
    let menus = dock.menus;
    // The tools come with the page they are for.
    let menu = create_memo(move || match covered.get() {
        true => Vec::new(),
        false => dock_menu_items(menus.read_only(), shown.get()),
    });
    DockStackPage {
        title,
        notice,
        icon,
        back,
        menu,
        marks,
    }
}

fn switcher_handle(
    dock: State,
    shown: Memo<Option<TabId>>,
    switching: Signal<bool>,
) -> DockSwitcherHandle {
    let state = dock.state;
    dock.leave_to_carry(switching);
    let here = create_memo(move || {
        let tab = shown.get()?;
        Some(state.with(|state| state.documents_of(Entry::Tab(tab))))
    });
    // What is there always, alone in its tab, is a row, and any other tab a card for each document.
    let is_row = move |documents: &[Entry]| match documents {
        [only] => !dock.entry_closable(*only),
        _ => false,
    };
    let documents = create_memo(move || {
        let documents = here.get().map(|here| here.documents);
        documents
            .filter(|documents| !is_row(documents))
            .unwrap_or_default()
    });
    let others = move |rows: bool, tabs: fn(&DockState) -> Vec<TabId>| {
        create_memo(move || {
            let mut entries = Vec::new();
            state.with(|state| {
                for tab in state.switchable(tabs(state)) {
                    let entry = state.documents_of(Entry::Tab(tab)).tab;
                    if !entries.contains(&entry) {
                        entries.push(entry);
                    }
                }
            });
            entries.retain(|entry| {
                let row = is_row(&state.with(|state| state.documents(*entry)));
                let shown = here.with(|here| here.as_ref().is_some_and(|here| here.tab == *entry));
                row == rows && (row || !shown)
            });
            entries
        })
    };
    DockSwitcherHandle {
        open: switching.read_only(),
        close: Callback::new(move |()| switching.set(false)),
        places: Func::new(move |()| dock.places(None, |_| shown.get())),
        go_to: Callback::new(move |place| {
            switching.set(false);
            if let Some(tab) = shown.get_untracked() {
                dock.go_to_place(tab, place);
            }
        }),
        documents,
        adds: create_memo(move || shown.get().and_then(|tab| dock.adds_beside(tab)).is_some()),
        add: Callback::new(move |()| {
            switching.set(false);
            let beside = untrack(|| shown.get().and_then(|tab| dock.adds_beside(tab)));
            if let Some(beside) = beside {
                dock.on_add.call(beside);
            }
        }),
        tabs: others(false, DockState::recent_tabs),
        closed: create_memo(move || {
            let closed = dock.closed;
            closed.with(|closed| closed.iter().map(|closed| closed.tab).collect())
        }),
        fixed: others(true, DockState::all_tabs),
        closed_card: Func::new(move |tab: TabId| {
            let held = create_memo(move || {
                let closed = dock.closed;
                closed.with(|closed| closed.iter().find(|closed| closed.tab == tab).cloned())
            });
            DockSwitcherCardHandle {
                test_key: format!("closed.{}", tab.value()),
                title: create_memo(move || held.get().map(|held| held.title).unwrap_or_default()),
                icon: create_memo(move || held.get()?.icon),
                current: create_memo(|| false),
                closable: false,
                menu: create_memo(Vec::new),
                pick: Callback::new(move |()| {
                    switching.set(false);
                    dock.on_open.call(tab);
                }),
                close: Callback::new(|()| {}),
                carry: None,
            }
        }),
        card: Func::new(move |entry: Entry| {
            // What stands for it is the document it shows; picking it shows that one's own tab.
            let shown = move || state.with(|state| state.documents_of(entry).shown());
            let document = create_memo(move || dock.document_tab(shown()));
            let tab = create_memo(move || {
                let document = document.get()?;
                Some(state.with(|state| state.shown_of(document)))
            });
            let count = move || state.with(|state| state.documents(entry).len());
            DockSwitcherCardHandle {
                test_key: untrack(|| document.get().map(|tab| dock.test_key(tab)))
                    .unwrap_or_default(),
                title: create_memo(move || {
                    let title = document.get().map(|tab| dock.title(tab));
                    several(title.unwrap_or_default(), count())
                }),
                icon: create_memo(move || document.get().and_then(|tab| dock.icon(tab))),
                current: create_memo(move || {
                    here.with(|here| here.as_ref().is_some_and(|here| here.shown() == entry))
                }),
                closable: untrack(|| dock.entry_closable(entry)),
                menu: create_memo(move || {
                    let beside = dock.put_beside(shown());
                    let mut items = Vec::from_iter(beside.map(|beside| MenuNode::action(&beside)));
                    let own = dock_menu_items(dock.menus.read_only(), tab.get());
                    if !items.is_empty() && !own.is_empty() {
                        items.push(MenuNode::Separator);
                    }
                    items.extend(own);
                    closing_switcher(items, switching)
                }),
                pick: Callback::new(move |()| {
                    // A mouse that carries it lets go over it.
                    if dock.carried.with_untracked(Option::is_some) {
                        return;
                    }
                    switching.set(false);
                    if dock.put_in_half(untrack(shown)) {
                        return;
                    }
                    if let Some(tab) = tab.get_untracked() {
                        dock.edit(|state| {
                            state.show(tab);
                            state.share_halves(None);
                        });
                        dock.give_keyboard(tab);
                    }
                }),
                close: Callback::new(move |()| dock.close_entry(entry)),
                carry: Some(DockCardCarry::new(dock, create_memo(shown))),
            }
        }),
    }
}

fn closing_switcher(nodes: Vec<MenuNode>, switching: Signal<bool>) -> Vec<MenuNode> {
    nodes
        .into_iter()
        .map(|node| match node {
            MenuNode::Action { action, label } => {
                let run = action.clone();
                let mut closing = Action::new(action.id().to_owned(), action.label(), move || {
                    switching.set(false);
                    run.run();
                })
                .glyph(action.glyph())
                .enabled(action.enabled())
                .why(action.why());
                closing = match (action.checked(), action.is_radio()) {
                    (None, _) => closing,
                    (Some(checked), false) => closing.checked(checked),
                    (Some(checked), true) => closing.radio(checked),
                };
                if action.is_danger() {
                    closing = closing.danger();
                }
                for chord in action.shortcuts() {
                    closing = closing.shortcut(*chord);
                }
                MenuNode::Action {
                    action: closing.detached(),
                    label,
                }
            }
            MenuNode::Submenu(mut submenu) => {
                submenu.items = closing_switcher(std::mem::take(&mut submenu.items), switching);
                MenuNode::Submenu(submenu)
            }
            MenuNode::Separator => MenuNode::Separator,
        })
        .collect()
}

#[component]
fn DockTiles(dock: State) -> NodeId {
    let current = dock.state;
    let windows = create_memo(move || {
        let mut windows = current.with(DockState::shown_windows);
        windows.sort();
        windows
    });
    // A carried tab or pane lands on a place the dock's layout offers (`State::spec`), and the
    // dock parts for it there.
    let tiles = NodeRef::new();
    let site = use_drop_site(
        Func::new(move |carry: DockCarry| {
            carry.dock == dock.id && !matches!(carry.dragged, DockDragged::Bar(_))
        }),
        Func::new(move |carry: DockCarry| dock.spec(carry.dragged, tiles)),
        Callback::new(move |(carry, place): (DockCarry, fluid::DockPlace)| {
            dock.commit_drop(carry.dragged, place)
        }),
    );
    dock.follow_place(site.over);
    dock.return_keyboard_after_carry();
    let built = view! {
        <List @node_ref=&tiles spacing=0.0>
            <Dynamic value={move || current.with(DockState::main)}>|surface: SurfaceId| {
                let dock = dock;
                view! {
                    <ListItem grow=1.0>
                        <DockTreeView dock tree={Tree::Surface(surface)} />
                    </ListItem>
                }
            }</Dynamic>
            <ForEach value={windows}>|surface: SurfaceId| {
                let dock = dock;
                view! {
                    <DockWindowView dock surface />
                }
            }</ForEach>
            <DockBarWindows dock />
            <fluid::DockWindowAfter dock />
        </List>
    };
    built
}

#[component]
fn PlainBar(handle: DockBarHandle) -> NodeId {
    let DockBarHandle {
        vertical,
        grip,
        tabs,
        ..
    } = handle;
    let direction = match vertical {
        true => Direction::Vertical,
        false => Direction::Horizontal,
    };
    view! {
        <List direction spacing=0.0>{grip}{tabs}</List>
    }
}

struct ChromeParts {
    /// Whether it is a floating window's own.
    window: bool,
    vertical: bool,
    sidebar_width: Memo<f32>,
    sidebar_splitter: Option<NodeId>,
    bar: Option<DockBarHandle>,
    bar_shown: Memo<bool>,
    leaf: Option<LeafId>,
    body: NodeId,
}

#[component]
fn DockChrome(dock: State, parts: ChromeParts) -> NodeId {
    let ChromeParts {
        window,
        vertical,
        sidebar_width,
        sidebar_splitter,
        bar,
        bar_shown,
        leaf,
        body,
    } = parts;
    let bar = bar.map(|handle| {
        let face = dock.bar.call(handle);
        let press = beui_components_unstyled::Press::new().on_press(move |press: PointerPress| {
            if let Some(leaf) = leaf {
                dock.chrome_pressed(leaf, Some(press.pos));
            }
        });
        view! {
            <Interactive
                press_focus=false
                touch_target=false
                presses={press.presses()}
                on_pointer={press.on_pointer()}
                children={face}
            />
        }
    });
    let direction = match vertical {
        true => Direction::Horizontal,
        false => Direction::Vertical,
    };
    let split = create_memo({
        let split = sidebar_splitter.is_some();
        move || split && bar_shown.get()
    });
    // The splitter is held from past either side of the seam it is.
    let beside = move || Sides::ZERO.left(sidebar_width.get() - dock.reach);
    let content = view! {
        <Layers>
            <List direction spacing=0.0>
                <Show value={bar_shown}>
                    <ListItem length={sidebar_length(vertical, sidebar_width)}>
                        <Portal node={bar} />
                    </ListItem>
                </Show>
                <Show value={split}>
                    <ListItem length={dock.thickness}>
                        <Frame />
                    </ListItem>
                </Show>
                <ListItem grow=1.0>{body}</ListItem>
            </List>
            {sidebar_splitter.map(|splitter| view! {
                <Show value={split}>
                    <Frame padding={beside} align={Align2::new(Align::Start, Align::Stretch)}>
                        <Frame width={dock.thickness + 2.0 * dock.reach}>
                            <Portal node={splitter} />
                        </Frame>
                    </Frame>
                </Show>
            })}
        </Layers>
    };
    let see_through = create_memo(move || {
        let shows = |leaf| dock.state.with(|state| state.shows_see_through(leaf));
        leaf.is_some_and(shows)
    });
    let state = dock.state;
    let inside = create_memo(move || {
        let leaf = leaf.filter(|_| !window);
        leaf.is_some_and(|leaf| state.with(|state| state.is_nested(leaf) || in_window(state, leaf)))
    });
    dock.chrome.call(DockChromeHandle {
        window,
        inside,
        see_through,
        content,
    })
}

/// What `group` holds, with the bars of the tab it is joined in the place of around it.
#[component]
fn DockGroupView(dock: State, group: GroupId) -> NodeId {
    let host = dock
        .state
        .with_untracked(|state| state.group_key(group).and_then(joined_host));
    let tree = Tree::Group(group);
    let Some(host) = host else {
        return view! {
            <DockTreeView dock tree />
        };
    };
    let owner = create_memo(move || vec![host]);
    view! {
        <DockBarred dock holder={BarHolder::Tabs(owner)}>
            <DockTreeView dock tree />
        </DockBarred>
    }
}

#[component]
fn DockTreeView(dock: State, tree: Tree) -> NodeId {
    let state = dock.state;
    let mode = dock.mode;
    let staged = create_memo(move || {
        mode.get() != DockMode::Tiled && state.with(|state| state.stage_of(tree).is_some())
    });
    let within = NodeRef::new();
    let beside = create_memo(move || state.with(|state| state.first_page_pane(tree).is_some()));
    view! {
        <List @node_ref=&within spacing=0.0>
            <Show
                value={staged}
                fallback={move || view! {
                    <ListItem grow=1.0>
                        <DockTreeCanvas dock tree />
                    </ListItem>
                }}
            >
                <ListItem grow=1.0>
                    <DockCompactView dock tree />
                </ListItem>
            </Show>
            <Show value={beside}>
                <beside::DockPaneOver dock tree within />
            </Show>
        </List>
    }
}

#[component]
fn DockTreeCanvas(
    dock: State,
    tree: Tree,
    #[prop(default = None)] hoisted: Prop<Option<LeafId>>,
) -> NodeId {
    let canvas = NodeRef::new();
    dock.panes.value().borrow_mut().insert(tree, canvas);
    on_cleanup(move || {
        dock.panes.try_with(|panes| {
            let mut panes = panes.borrow_mut();
            if panes
                .get(&tree)
                .is_some_and(|current| current.try_get() == canvas.try_get())
            {
                panes.remove(&tree);
            }
        });
    });
    let state = dock.state;
    let shape = create_memo(move || state.with(|state| dock.shape(state, tree)));
    let floats = match tree {
        Tree::Surface(surface) => {
            state.with_untracked(|state| state.window_rect(surface).is_some())
        }
        Tree::Group(_) => false,
    };
    let area = dock.rect;
    let opens = dock.opens;
    let waiting = create_memo(move || floats && !opens.get() && area.get().size() == Vec2::ZERO);
    let leaves = create_memo(move || match waiting.get() {
        true => Vec::new(),
        false => shape.with(|shape| shape.as_ref().map(DockShape::leaves).unwrap_or_default()),
    });
    let splits = create_memo(move || {
        shape.with(|shape| shape.as_ref().map(DockShape::splits).unwrap_or_default())
    });
    // While a carried tab or pane is over a place, the panes are laid out as the drop there
    // would leave them, and spring between that and where they were drawn.
    let target = create_memo(move || {
        let after = dock.previewed()?;
        dock.shape_after(&after, tree)
    });
    let (parting, arrangement) = fluid::parted(dock, shape, target);
    let hoisted = hoisted.get_untracked();
    let built = view! {
        <Canvas @node_ref=&canvas arrangement>
            <ForEach value={leaves}>|leaf: LeafId| {
                let dock = dock;
                let hoisted = hoisted == Some(leaf);
                provide_context(fluid::Springing::new(parting, leaf));
                view! {
                    <CanvasItem arranged={leaf_key(leaf)}>
                        <DockPanelView dock leaf hoisted />
                    </CanvasItem>
                }
            }</ForEach>
            <ForEach value={splits}>|split: SplitId| {
                let dock = dock;
                view! {
                    <CanvasItem arranged={split_key(split)}>
                        <DockSplitterView dock tree={Some(tree)} split />
                    </CanvasItem>
                }
            }</ForEach>
            <fluid::DockOpenings dock shape target parting />
        </Canvas>
    };
    built
}

fn leaf_key(leaf: LeafId) -> u64 {
    leaf.raw() * 2
}

fn split_key(split: SplitId) -> u64 {
    split.raw() * 2 + 1
}

/// The splitters between a tree's panes, and the pixels both lie on.
#[derive(Clone, Copy)]
struct Splitters {
    thickness: f32,
    /// How far past either side of its seam each is reached from.
    reach: f32,
    grid: PixelGrid,
}

/// Where `shape`'s panes and splitters lie in `area`, their edges on whole pixels, so that what is
/// laid out for where a pane comes to rest is as large at each place before.
fn arranged(shape: &DockShape, area: Rect, splitters: Splitters) -> Vec<(u64, Rect)> {
    let Splitters {
        thickness,
        reach,
        grid,
    } = splitters;
    let layout = shape.layout(area, thickness);
    let leaves = layout
        .leaves
        .iter()
        .map(|(leaf, rect)| (leaf_key(*leaf), snapped(*rect, grid)));
    let reach = grid.snap(reach);
    let splits = layout.splitters.iter().map(|splitter| {
        let outset = match splitter.direction {
            Direction::Horizontal => vec2(reach, 0.0),
            Direction::Vertical => vec2(0.0, reach),
        };
        let handle = snapped(splitter.handle, grid);
        (split_key(splitter.id), handle.expand2(outset))
    });
    leaves.chain(splits).collect()
}

/// `rect` with its edges on whole pixels.
fn snapped(rect: Rect, grid: PixelGrid) -> Rect {
    let snap = |at: Pos2| pos2(grid.snap(at.x), grid.snap(at.y));
    Rect::from_min_max(snap(rect.min), snap(rect.max))
}

#[component]
fn DockPanelView(dock: State, leaf: LeafId, hoisted: bool) -> NodeId {
    let state = dock.state;
    let bar_shown = create_memo(move || state.with(|state| !barless(state, leaf)));
    let sidebar_width = dock.sidebar_width(Some(leaf));
    let icons_only = dock.icons_only(Some(leaf));
    let close = Callback::new(move |()| dock.close_leaf(leaf));
    let menu = dock.leaf_menu(Some(leaf));
    let closable = dock.all_closable(move |_| vec![leaf]);
    let moved = modifier_claims(dock.drag_modifier);
    let goes_back = goes_back_claims(dock, leaf);
    let claimed = create_memo(move || [moved.get(), goes_back.get()].concat());
    let resized = modifier_resize(dock, Resized::Docked);
    let shape = move || {
        let bare = state.with(|state| state.is_bare(leaf));
        let vertical = !hoisted && !bare && state.with(|state| state.is_vertical(leaf));
        (vertical, bare)
    };
    let press = beui_components_unstyled::Press::new()
        .on_press(move |press: PointerPress| {
            if dock.modifier_held(press.modifiers) {
                return;
            }
            let hosted = dock.state.with_untracked(|state| state.active_entry(leaf));
            let inside = hosted
                .and_then(Entry::group)
                .and_then(|group| dock.pane_rect(Tree::Group(group)))
                .is_some_and(|inner| inner.contains(press.pos));
            if !inside {
                dock.edit(|state| state.focus(leaf));
                dock.release_dialog_focus();
            }
        })
        .listening(beui_components_unstyled::gestures::secondary_drag(resized));
    let pressed = press.on_pointer();
    let pane = view! {
        <Interactive
            touch_target=false
            claims={claimed}
            presses={press.presses()}
            on_pointer={move |input: PointerInput| {
                dock.back_pressed(leaf, input) || pressed.call(input)
            }}
        >
            <List spacing=0.0>
                <Dynamic value={shape}>|(vertical, bare): (bool, bool)| {
                    let dock = dock;
                    let bar = (!hoisted && !bare).then(|| DockBarHandle {
                        window: false,
                        vertical,
                        icons_only,
                        grip: Some(view! {
                            <DockPaneGrip
                                dock={dock}
                                leaf
                                vertical
                                pane={GripPane { menu, closable, close }}
                            />
                        }),
                        tabs: Some(view! {
                            <DockTabBar dock={dock} leaf vertical />
                        }),
                        title: create_memo(String::new),
                        beside: Some(dock.beside_handle(leaf)),
                        back: Some(dock.back_handle(leaf, None)),
                        closable,
                        menu,
                        close,
                        test_prefix: dock.pane_test_id("dock", leaf),
                    });
                    let parts = ChromeParts {
                        window: false,
                        vertical,
                        sidebar_width,
                        sidebar_splitter: (vertical && !hoisted).then(|| view! {
                            <DockSidebarSplitter dock={dock} leaf />
                        }),
                        bar,
                        bar_shown,
                        leaf: Some(leaf),
                        body: view! {
                            <DockPanelBody dock={dock} leaf />
                        },
                    };
                    view! {
                        <ListItem grow=1.0>
                            <DockChrome dock parts />
                        </ListItem>
                    }
                }</Dynamic>
            </List>
        </Interactive>
    };
    view! {
        <Layers>
            {pane}
            <fluid::DockJoined dock leaf whole=true />
        </Layers>
    }
}

#[component]
fn DockPaneGrip(dock: State, leaf: LeafId, vertical: bool, pane: GripPane) -> NodeId {
    let state = dock.state;
    let lock = create_memo(move || {
        state.with(|state| state.lock_of(leaf).map(|place| state.is_locked(&place)))
    });
    let face = dock.grip.call(DockGripHandle {
        floating: false,
        vertical,
        locked: create_memo(move || lock.get() == Some(true)),
    });
    let menu = dock.menu;
    let title = create_memo(move || dock.dragged_title(DockDragged::Pane(leaf)));
    let icons = create_memo(move || dock.dragged_icons(DockDragged::Pane(leaf)));
    let preview = dock.preview;
    let dragged = DockDragged::Pane(leaf);
    let drag = Func::new(move |_: PointerPress| {
        Some(
            Carry::new(dock.carry(dragged))
                .scrolls(CarryScrolls::Lists)
                .preview(move || preview.call(DockPreviewHandle::Floating { title, icons }))
                .outside(move |_| dock.drop_outside(dragged)),
        )
    });
    let drag_source = beui_components_unstyled::DragSource::new(drag)
        .drag(beui_components_unstyled::Drag::new())
        .build();
    view! {
        <Interactive
            @node_ref={&drag_source.node()}
            presses={drag_source.presses()}
            every_sample={drag_source.every_sample()}
            on_pointer={drag_source.on_pointer()}
            takes={drag_source.takes(FingerClaim::all())}
            @test_id={dock.pane_test_id("dock.grip", leaf)}
            cursor=CursorIcon::Grab
        >
            <beui_components_unstyled::CarryFace carried={drag_source.clone()}>
                <GripMenu
                    menu
                    vertical
                    icons_only={dock.icons_only(Some(leaf))}
                    pane
                    lock
                    toggle={move || dock.toggle_vertical(leaf)}
                    toggle_icons={move || dock.toggle_icons_only(leaf)}
                    toggle_lock={move || dock.toggle_lock(leaf)}
                >
                    {face}
                </GripMenu>
            </beui_components_unstyled::CarryFace>
        </Interactive>
    }
}

/// What a pane shows under its row of tabs. It parts alone, the row staying where it is, for a tab or
/// pane carried over a place inside the tab it shows (`DockDrop::Within`).
#[component]
fn DockPanelBody(dock: State, leaf: LeafId) -> NodeId {
    let shape = create_memo(move || Some(DockShape::Leaf(leaf)));
    let target = create_memo(move || dock.parted_within(leaf));
    let (parting, arrangement) = fluid::parted(dock, shape, target);
    provide_context(fluid::Springing::new(parting, leaf));
    // The document there takes its place in the row its pane would have, which it slides out from under.
    let kept = create_memo(move || dock.kept_within(leaf));
    let slide = ComponentRef::new();
    // The canvas passes on no insets (`fluid::DockHeldSize`).
    let covers = create_signal(Sides::ZERO);
    let parted = view! {
        <Frame takes_insets={InsetSides::ALL} on_insets={covers}>
            <Canvas arrangement>
                <CanvasItem arranged={leaf_key(leaf)} clip=false>
                    <Frame padding={covers}>
                        <List spacing=0.0>
                            <Show value={move || kept.with(Option::is_some)}>
                                <ListItem sticky=true>
                                    <Dynamic
                                        value={kept}
                                        fallback={|| view! {
                                            <Frame />
                                        }}
                                    >|kept: LeafId|
                                        <fluid::DockRowAfter dock leaf=kept />
                                    </Dynamic>
                                </ListItem>
                            </Show>
                            <ListItem grow=1.0>
                                <Glide api=slide on={kept}>
                                    <DockPage dock leaf />
                                </Glide>
                            </ListItem>
                        </List>
                    </Frame>
                </CanvasItem>
                <fluid::DockOpenings dock shape target parting />
            </Canvas>
        </Frame>
    };
    let moves = dock.counts_moving();
    let slide: GlideApi = slide.get();
    create_effect_on(move || slide.gliding(), move |&slides, _| moves(slides));
    view! {
        <Layers>
            {parted}
            <fluid::DockJoined dock leaf whole=false />
        </Layers>
    }
}

/// What the pane `leaf` shows of `shown`, a tab of it.
#[component]
fn DockTabBody(dock: State, leaf: LeafId, shown: Memo<Option<TabId>>) -> NodeId {
    // Of the tab shown here, as a page that stays while the next one opens is no longer the pane's.
    let see_through = create_memo(move || dock.is_bare(shown.get()));
    let shape = dock.plate_shape(leaf);
    let occupied = create_memo(move || shown.with(Option::is_some));
    view! {
        <DockPlate dock see_through shape>
            <List spacing=0.0>
                <Show
                    value={occupied}
                    fallback={move || view! {
                        <ListItem grow=1.0>
                            <EmptyPane dock leaf />
                        </ListItem>
                    }}
                >
                    <ListItem grow=1.0>
                        <DockShownBody dock shown />
                    </ListItem>
                </Show>
            </List>
        </DockPlate>
    }
}

/// `children` on the plate a pane's content lies on.
#[component]
fn DockPlate(
    dock: State,
    see_through: Memo<bool>,
    shape: Memo<DockPlateShape>,
    children: NodeId,
) -> NodeId {
    dock.plate.call(DockPlateHandle {
        see_through,
        shape,
        body: children,
    })
}

/// What an empty pane shows, told which pane it is (`use_dock_pane`).
#[component]
fn EmptyPane(dock: State, leaf: LeafId) -> NodeId {
    provide_context(DockPaneControl::new(
        leaf,
        Callback::new(move |leaf: LeafId| {
            dock.content_keyboard.set(None);
            if dock.state.with_untracked(|state| state.focused_leaf()) != Some(leaf) {
                dock.edit(|state| state.focus(leaf));
            }
        }),
    ));
    dock.empty.call(leaf)
}

/// The host a dock lends its bars to: its answers, and where a lent bar's requests go
/// (`DockHostLayout::apply`, which forwards them while the host holds the bar).
#[derive(Clone, Copy)]
pub(crate) struct BarsLent {
    pub(crate) hosted: Memo<Option<beui_dock::DockHosted>>,
    /// The bars whose views the host has.
    pub(crate) taken: Signal<HashSet<TabId>>,
    pub(crate) request: Callback<DockRequest>,
}

/// Notes the dock's `KeepAlive`, which it is built inside, for the bars shown from outside it.
#[component]
fn WithinKeepAlive(dock: State, #[prop(children)] content: Build<NodeId>) -> NodeId {
    *dock.keeping.value().borrow_mut() = keep_alive();
    content.call()
}

impl State {
    /// `bar`'s panel, which the dock's `KeepAlive` keeps, shown where its host places the bars
    /// the dock lends it (`DockHost`'s `bars`), from outside that `KeepAlive`: one panel,
    /// whichever shows it. None before the dock is built.
    pub(crate) fn lent_bar(&self, bar: TabId) -> Option<NodeId> {
        let within = self.keeping.try_value()?.borrow().clone()?;
        Some(self.kept(Held::Bar(bar), Some(within)))
    }
}

/// What the dock's `KeepAlive` keeps while hidden: a tab's panel or a bar's.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Held {
    Panel(TabId),
    Bar(TabId),
}

/// `tab`'s panel, kept built and paused while no `DockPanel` shows it.
#[component]
fn DockPanel(dock: State, tab: Prop<Option<TabId>>) -> NodeId {
    view! {
        <Dynamic
            value={tab}
            fallback={|| view! {
                <Frame />
            }}
        >|tab: TabId| {
            dock.count_showing(tab);
            dock.kept(Held::Panel(tab), None)
        }</Dynamic>
    }
}

/// Gives the keyboard to the panel `given` names once `shown`'s `DockPanel` shows it: an effect
/// made after that view, so it runs after the view's control flow has put the panel in.
fn give_keyboard_once_shown(
    dock: State,
    shown: Signal<Option<TabId>>,
    given: StoredCell<Option<TabId>>,
) {
    create_effect(move || {
        shown.with(|_| ());
        let Some(tab) = given.try_get().flatten() else {
            return;
        };
        if shown.get() != Some(tab) {
            given.set(None);
            return;
        }
        // Again once the panel is built, which can be after its tab is shown.
        if !dock.panels.with(|panels| panels.contains_key(&tab)) {
            return;
        }
        given.set(None);
        untrack(|| dock.give_keyboard(tab));
    });
}

#[component]
fn DockShownBody(dock: State, shown: Memo<Option<TabId>>) -> NodeId {
    let state = dock.state;
    let away = create_memo(move || state.with(DockState::fullscreen));
    let panel = create_signal(None);
    let given = StoredCell::new(None);
    create_effect_on(
        move || shown.get().filter(|tab| away.get() != Some(*tab)),
        move |&tab, previous| {
            let left = previous
                .copied()
                .flatten()
                .filter(|left| Some(*left) != tab);
            let held = left.is_some_and(|left| dock.remember_focus(left));
            let moved = dock.takes_after_move(tab);
            given.set(tab.filter(|_| held || moved));
            panel.set(tab);
        },
    );
    let gone = dock.away_from(shown);
    let left = create_memo(move || gone.with(Option::is_some));
    let owner = create_memo(move || shown.get().into_iter().collect());
    let occupied = create_memo(move || shown.with(Option::is_some) && gone.with(Option::is_none));
    let view = view! {
        <List spacing=0.0>
            <Show value={occupied}>
                <ListItem grow=1.0>
                    <DockBarred dock holder={BarHolder::Tabs(owner)}>
                        <fluid::DockHeldSize dock tab={panel}>
                            <DockPanel dock tab={panel} />
                        </fluid::DockHeldSize>
                    </DockBarred>
                </ListItem>
            </Show>
            <Show value={left}>
                <ListItem grow=1.0>
                    <DockAway dock gone />
                </ListItem>
            </Show>
        </List>
    };
    give_keyboard_once_shown(dock, panel, given);
    view
}

#[component]
fn DockTabBar(
    dock: State,
    leaf: LeafId,
    vertical: bool,
    #[prop(default = false)] last: Prop<bool>,
) -> NodeId {
    let ends = last.memo();
    let length = RowLength::new();
    let strip = length.strip;
    let path = (!vertical).then(|| dock.path_handle(leaf, None, length));
    let tab_list = NodeRef::new();
    on_cleanup(move || {
        dock.bars.try_with(|bars| {
            let mut bars = bars.borrow_mut();
            if bars
                .get(&leaf)
                .is_some_and(|current| current.strip.try_get() == strip.try_get())
            {
                bars.remove(&leaf);
            }
        });
    });
    let direction = match vertical {
        true => Direction::Vertical,
        false => Direction::Horizontal,
    };
    let state = dock.state;
    let entries = create_memo(move || state.with(|state| state.entries(leaf)));
    let preview = dock.preview;
    view! {
        <Reorder
            value={entries}
            direction
            payload={Func::new(move |entry: Entry| Some(dock.carry(dock.dragged_as(entry))))}
            accepts={Func::new(move |carry: DockCarry| {
                carry.dock == dock.id && dock.bar_admits(leaf, carry.dragged)
            })}
            scrolls=CarryScrolls::Lists
            text={move |entry: Entry| dock.entry_title(entry)}
            into={Func::new(move |(carry, onto): (DockCarry, Entry)| {
                dock.bar_takes_into(leaf, carry.dragged, onto)
            })}
            ground={Func::new(move |()| dock.ground_of_row(leaf))}
            on_move={move |moved: ReorderMove<Entry, DockCarry>| dock.move_into_bar(leaf, moved)}
            on_into={move |(carry, onto): (DockCarry, Entry)| {
                if let Some(place) = dock.place_into(leaf, carry.dragged, onto) {
                    dock.commit_drop(carry.dragged, place);
                }
            }}
            on_outside={move |(carry, _): (DockCarry, DragPoint)| dock.drop_outside(carry.dragged)}
            preview={move |carry: DockCarry| {
                let dragged = carry.dragged;
                preview.call(DockPreviewHandle::Floating {
                    title: create_memo(move || dock.dragged_title(dragged)),
                    icons: create_memo(move || dock.dragged_icons(dragged)),
                })
            }}
        >|reorder: ReorderHandle<Entry, DockCarry>| {
            dock.bars.value().borrow_mut().insert(leaf, TabBar {
                strip,
                tabs: tab_list,
            });
            dock.part_for_bar(leaf, reorder.gap, reorder.visited, reorder.into);
            let moves = dock.counts_moving();
            create_effect_on(move || reorder.moving.get(), move |&moving, _| moves(moving));
            let order = reorder.order;
            let selected = create_memo(move || state.with(|state| state.active_entry(leaf)));
            let pick = Callback::new(move |entry: Entry| {
                dock.edit(|state| state.show_entry(entry));
                dock.release_dialog_focus();
                // Its arrows picked it, rather than a press as another's name was typed there.
                let picked = dock.naming.get_untracked().is_none()
                    && tab_list
                        .try_get()
                        .is_some_and(|tabs| tabs.focus_is_within());
                let shown = dock.state.with_untracked(|state| state.shown_tab(entry));
                if let Some(tab) = shown.filter(|_| !picked) {
                    dock.give_keyboard(tab);
                }
            });
            // Scrolls the tab of `entry` into view, if it is out of view; false while it has no node.
            let handles = dock.handles;
            let node_of = move |entry: Entry| {
                let tab = state.with_untracked(|state| state.entry_tabs(entry).first().copied());
                handles.with_untracked(|handles| {
                    tab.and_then(|tab| handles.get(&tab))
                        .and_then(|(handle, _)| handle.try_get())
                })
            };
            let reveal = move |entry: Entry| {
                let node = node_of(entry);
                node.inspect(|node| node.reveal()).is_some()
            };
            // Whether the shown tab is to stay in sight: until a scroll takes it out of it.
            let kept = StoredCell::new(true);
            // Another tab shown, picked from the strip's menu or by a key, scrolls into view.
            let revealed = StoredCell::new(selected.get_untracked());
            create_effect(move || {
                let Some(entry) = selected.get() else {
                    return;
                };
                // Tracked: a tab shown before its node is made is revealed once it is.
                handles.with(|_| ());
                if revealed.get() != Some(entry) && reveal(entry) {
                    revealed.set(Some(entry));
                    kept.set(true);
                }
            });
            let menu = strip_menu(dock, entries, selected, move |entry| pick.call(entry));
            let icons_only = dock.icons_only(Some(leaf));
            let last = create_selector(move || entries.with(|entries| entries.last().copied()));
            let lone = create_memo(move || entries.with(Vec::len) == 1);
            on_key(
                KeyAt::Node(tab_list),
                KeyPhase::Bubble,
                KeyReveal::Focus,
                move |event| {
                    let press = event.press();
                    let asks = press.is_some_and(|press| press.pressed && press.key == Key::F2);
                    let shown = selected.get_untracked().filter(|_| asks);
                    shown.is_some_and(|entry| dock.name_in(entry, icons_only))
                },
            );
            let tabs = view! {
                <Choice
                    @node_ref=&tab_list
                    values={order}
                    selected={Binding::new(selected, move |entry: Option<Entry>| {
                        if let Some(entry) = entry {
                            pick.call(entry);
                        }
                    })}
                    kind=ChoiceKind::Tabs
                    hand_off=false
                    cursor=CursorIcon::Default
                    direction
                >
                    <List direction spacing={dock.tab_spacing}>
                        <ForEach value={order} handle={reorder.rows}>|entry: Entry| {
                            let dock = dock;
                            view! {
                                <ListItem
                                    shrink={move || match lone.get() {
                                        true => 1.0,
                                        false => 0.0,
                                    }}
                                >
                                    <ReorderEntry reorder item=entry>|row: ReorderEntryHandle|
                                        <ChoiceOption
                                            value=entry
                                            label={move || dock.entry_title(entry)}
                                        >|handle: ChoiceOptionHandle|
                                            <DockTabView
                                                dock
                                                leaf
                                                entry
                                                last
                                                icons_only
                                                path
                                                handle
                                                takes={row.takes}
                                                vertical
                                            />
                                        </ChoiceOption>
                                    </ReorderEntry>
                                </ListItem>
                            }
                        }</ForEach>
                    </List>
                </Choice>
            };
            // Tabs or a strip laid at another length (a tab renamed, the pane narrowed) keep the
            // shown tab in sight, unless a scroll had left it. One that is in sight is left
            // alone, so the page a dock sits in does not scroll to it.
            let was = StoredCell::new(None);
            let on_scroll = Callback::new(move |position: ScrollPosition| {
                length.heard(position);
                let place = selected.get_untracked().and_then(|entry| {
                    let tab = window_rect(node_of(entry)?)?;
                    Some((entry, tab, window_rect(strip.try_get()?)?))
                });
                let Some((entry, tab, strip)) = place else {
                    return;
                };
                let from = direction.main(tab.min - strip.min);
                let to = direction.main(tab.max - strip.min);
                let starts = from <= SIGHT_SLACK;
                let ends = to >= position.viewport - SIGHT_SLACK;
                // One longer than the strip is in sight as it fills it.
                let in_sight = (starts && ends)
                    || (from >= -SIGHT_SLACK && to <= position.viewport + SIGHT_SLACK);
                let lengths = (position.content, position.viewport);
                match was.replace(Some(lengths)) {
                    None => {}
                    Some(was) if was == lengths => kept.set(in_sight),
                    Some(_) if kept.get() && !in_sight => {
                        reveal(entry);
                    }
                    Some(_) => {}
                }
            });
            let scroll = dock.strip.call(DockStripHandle {
                direction,
                tabs,
                last: ends,
                bare: create_memo(move || entries.with(Vec::is_empty)),
                menu,
                on_scroll,
                test_prefix: dock.pane_test_id("dock", leaf),
            });
            strip.fill(scroll);
            scroll
        }</Reorder>
    }
}

#[component]
fn DockTabView(
    dock: State,
    leaf: LeafId,
    entry: Entry,
    /// The last entry of its bar.
    last: Selector<Option<Entry>>,
    icons_only: Memo<bool>,
    path: Option<DockPathHandle>,
    handle: ChoiceOptionHandle,
    /// Whether what is carried would go into this tab.
    takes: Memo<bool>,
    vertical: bool,
) -> NodeId {
    let ChoiceOptionHandle {
        selected,
        hovered,
        active,
        focused,
        ..
    } = handle;
    let title = create_memo(move || match dock.becomes(entry) {
        Some((after, then)) => dock.entry_title_in(Some(&after), then),
        None => dock.entry_title(entry),
    });
    let icons = create_memo(move || match dock.becomes(entry) {
        Some((after, then)) => dock.entry_icons_in(Some(&after), then),
        None => dock.entry_icons(entry),
    });
    let picture = create_memo(move || dock.entry_picture(entry));
    let unread = create_memo(move || dock.entry_unread(entry));
    let tabs = create_memo(move || dock.entry_tabs(entry));
    let has_next = create_memo(move || !last.is_selected(&Some(entry)));
    let dragged = create_memo(move || dock.carries(dock.dragged_as(entry)));
    let close = Callback::new(move |()| dock.close_entry(entry));
    let pinned = match entry {
        Entry::Group(group) => dock.state.with_untracked(|state| state.is_pinned(group)),
        Entry::Tab(_) => false,
    };
    let floating = dock.floats(leaf);
    let pane_focused = create_memo(move || dock.drawn(|state| lines_focus(state, leaf)));
    let closable = create_memo(move || dock.entry_closable(entry));
    let waiting = create_memo(move || tabs.with(|tabs| dock.waiting(tabs)));
    let notice =
        create_memo(move || tabs.with(|tabs| tabs.iter().find_map(|tab| dock.notice(*tab))));
    let naming =
        create_memo(move || dock.naming.get() == Some(entry) && dock.named_in(entry).is_some());
    let face = dock.tab.call(DockTabHandle {
        entry,
        leaf,
        floating,
        pinned,
        vertical,
        icons_only,
        title,
        icons,
        picture,
        unread,
        path,
        tabs,
        has_next,
        selected,
        pane_focused,
        hovered,
        active,
        focused,
        takes,
        dragged,
        closable,
        waiting,
        test_key: create_memo(move || dock.document_tab(entry).map(|tab| dock.test_key(tab))),
        notice,
        close,
        close_label: dock.close_label(leaf),
        naming,
        on_named: Callback::new(move |end: NameEnd| dock.named(entry, &title.get_untracked(), end)),
    });
    let tab_test_id = match entry {
        Entry::Tab(tab) => format!("dock.tab.{}", dock.test_key(tab)),
        Entry::Group(_) => String::new(),
    };
    let handle = NodeRef::new();
    let grouped_entry = matches!(entry, Entry::Group(_));
    let handles = dock.handles;
    create_effect(move || {
        let shown = tabs.get();
        handles.update(|handles| {
            handles.retain(|tab, (held, _)| *held != handle || shown.contains(tab));
            for tab in shown {
                let own = handles
                    .get(&tab)
                    .is_some_and(|(held, group)| *held != handle && !group);
                if !(grouped_entry && own) {
                    handles.insert(tab, (handle, grouped_entry));
                }
            }
        });
    });
    on_cleanup(move || {
        if handles.is_alive() {
            handles.update(|handles| handles.retain(|_, (held, _)| *held != handle));
        }
    });
    let press = beui_components_unstyled::Press::new()
        .on_click_at(move |press: PointerPress| {
            if press.clicks == 2 {
                dock.name_in(entry, icons_only);
            }
        })
        .on_middle_click(move || {
            if closable.get_untracked() {
                close.call(());
            }
        });
    view! {
        <ContextMenu
            @node_ref=&handle
            @test_id={tab_test_id}
            items={view! {
                <TabItems dock entry has_next />
            }}
        >||
            <List spacing=0.0>
                <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                    {face}
                </Interactive>
                <MenuPopup face={dock.menu} />
            </List>
        </ContextMenu>
    }
}

#[derive(Clone, Copy)]
struct GripPane {
    menu: Memo<Vec<MenuNode>>,
    closable: Memo<bool>,
    close: Callback<()>,
}

#[component]
fn GripMenu(
    menu: RenderFn<PopupHandle, NodeId>,
    vertical: bool,
    icons_only: Memo<bool>,
    pane: GripPane,
    lock: Memo<Option<bool>>,
    toggle: Callback<()>,
    toggle_icons: Callback<()>,
    toggle_lock: Callback<()>,
    children: NodeId,
) -> NodeId {
    let label = match vertical {
        true => "Show tabs across the top",
        false => "Show tabs in a sidebar",
    };
    let checked = create_memo(move || Some(icons_only.get()));
    let lockable = create_memo(move || lock.with(Option::is_some));
    let GripPane {
        menu: tab_menu,
        closable,
        close,
    } = pane;
    let tab_menu = create_memo(move || {
        let mut nodes = tab_menu.get();
        if !nodes.is_empty() {
            nodes.insert(0, MenuNode::Separator);
        }
        nodes
    });
    view! {
        <ContextMenu
            items={view! {
                <MenuItem label on_click={move || toggle.call(())} />
                <MenuItem label="Icons only" checked on_click={move || toggle_icons.call(())} />
                <MenuItem
                    label="Close all tabs"
                    disabled={move || !closable.get()}
                    on_click={move || close.call(())}
                />
                <Show value={lockable}>
                    <MenuItem
                        label="Locked"
                        checked={lock}
                        @test_id="dock.pane.locked"
                        on_click={move || toggle_lock.call(())}
                    />
                </Show>
                <MenuNodes nodes={tab_menu} />
            }}
        >||
            <List spacing=0.0>
                {children}
                <MenuPopup face=menu />
            </List>
        </ContextMenu>
    }
}

#[component]
fn DockSplitterView(dock: State, tree: Option<Tree>, split: SplitId) -> NodeId {
    let hovered = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let state = dock.state;
    let direction = match tree {
        Some(_) => state.with_untracked(|state| state.split_direction(split)),
        None => Some(untrack(|| dock.stacks_along())),
    };
    let direction = direction.unwrap_or(Direction::Horizontal);
    let size = create_memo(move || {
        let dragged = dock.dragged_splits.with(|splits| {
            let mut splits = splits.iter();
            splits.find(|(held, _)| *held == split).map(|(_, to)| *to)
        });
        dragged.unwrap_or_else(|| state.with(|state| state.split_size(split)))
    });
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Splitter);
        match size.get() {
            SplitSize::Fraction(fraction) => {
                node.set_numeric_value(f64::from(fraction * 100.0));
                node.set_max_numeric_value(100.0);
            }
            SplitSize::First(points) | SplitSize::Second(points) => {
                node.set_numeric_value(f64::from(points));
            }
        }
        node.set_min_numeric_value(0.0);
        node
    }));
    let face = dock.splitter.call(DockSplitterHandle {
        direction,
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
    });
    let carried = SplitterCarry {
        dock: dock.id,
        split,
    };
    let handle = NodeRef::new();
    // The splitter is carried on the board, lifted at a mouse's press: a `free` place over
    // its tree's canvas, the size the pointer moved it to.
    let site = use_drop_site(
        Func::new(move |carry: SplitterCarry| carry == carried),
        Func::new({
            move |_: SplitterCarry| {
                let area = match tree {
                    Some(tree) => {
                        let pane = |panes: &RefCell<HashMap<Tree, NodeRef>>| {
                            panes.borrow().get(&tree).copied()
                        };
                        dock.panes.try_with(pane).flatten()
                    }
                    None => Some(dock.stack_pane),
                };
                let space = beui_view::drag::space();
                let placed =
                    |node: Option<NodeRef>| node?.try_get().and_then(|node| space.placed(node));
                let (Some(area), Some((within, scale)), Some((at, _)), Some(splitter)) = (
                    area,
                    placed(area),
                    placed(Some(handle)),
                    dock.splitter_of(tree, split),
                ) else {
                    return beui_view::drag::floating();
                };
                // Where the splitter is in the canvas, which the item's rect is measured in.
                let home = (at.min - within.min) / scale;
                let (start, available) = (splitter.size, splitter.available(dock.thickness));
                beui_view::drag::free(area, move |rect: Rect| {
                    // A press that never moves leaves the size as it is, not clamped.
                    let travel = direction.main(rect.min.to_vec2() - home);
                    match travel == 0.0 {
                        true => start,
                        false => start.moved(available, travel),
                    }
                })
                .unbounded()
                // A keyboard carry steps as the arrows do.
                .stepped(SPLIT_STEP * available)
            }
        }),
        // It keeps the size the drop chose: the preview's effect may not have seen it yet.
        Callback::new(move |(_, next): (SplitterCarry, SplitSize)| {
            dock.drag_split(split, next);
            dock.drop_split(split, true);
        }),
    );
    create_effect_on(
        move || site.over.get(),
        move |over: &Option<SplitSize>, _| {
            // Written at once, not queued after input: the board hears the pointer once input
            // is over, and the size must reach this frame's layout.
            if let Some(next) = *over {
                dock.drag_split(split, next);
            }
        },
    );
    create_effect_on_change(
        move || drag_board().carries(&carried),
        move |held: &bool, _| {
            if !held {
                dock.drop_split(split, false);
            }
        },
    );
    on_cleanup(move || {
        if dock.dragged_splits.is_alive() {
            dock.drop_split(split, false);
        }
    });
    let drag_source = beui_components_unstyled::DragSource::new(move |_: PointerPress| {
        Some(
            Carry::new(carried)
                .drawn_by_site()
                .scrolls(CarryScrolls::Nothing)
                .reads_outside(),
        )
    })
    .drag(
        beui_components_unstyled::Drag::new()
            .press(beui_components_unstyled::Press::new().on_pressed_change(active)),
    )
    .focusable(true)
    .lifts_on_press(true)
    .lifts_on_space(false)
    .node(*&handle)
    .build();
    let node = view! {
        <Interactive
            @node_ref={&drag_source.node()}
            presses={drag_source.presses()}
            every_sample={drag_source.every_sample()}
            on_pointer={drag_source.on_pointer()}
            takes={drag_source.takes(FingerClaim::along(direction))}
            on_key={drag_source.on_key(move |press: KeyPress| {
                if !press.pressed {
                    return false;
                }
                let step = match (direction, press.key) {
                    (Direction::Horizontal, Key::ArrowLeft) => -SPLIT_STEP,
                    (Direction::Horizontal, Key::ArrowRight) => SPLIT_STEP,
                    (Direction::Vertical, Key::ArrowUp) => -SPLIT_STEP,
                    (Direction::Vertical, Key::ArrowDown) => SPLIT_STEP,
                    _ => return false,
                };
                let Some(splitter) = dock.splitter_of(tree, split) else {
                    return false;
                };
                let available = splitter.available(dock.thickness);
                let next = splitter.size.moved(available, step * available);
                dock.edit(|state| state.set_split_size(split, next));
                true
            })}
            @test_id={dock.splitter_test_id(split)}
            capture_presses=true
            focusable=true
            on_focus_change={focused}
            cursor={match direction {
                Direction::Horizontal => CursorIcon::ResizeHorizontal,
                Direction::Vertical => CursorIcon::ResizeVertical,
            }}
            on_hover_change={hovered}
        >
            <beui_components_unstyled::CarryFace carried={drag_source.clone()}>
                <Frame>{face}</Frame>
            </beui_components_unstyled::CarryFace>
        </Interactive>
    };
    above_embeds(node, Some(AboveEmbeds::Reaches));
    node
}

fn fitted(size: Vec2, bounds: Vec2) -> Vec2 {
    match bounds.x > 0.0 && bounds.y > 0.0 {
        true => size.min(bounds),
        false => size,
    }
}

/// The one of `grounds` that `rect` is mostly on.
fn ground_of(rect: Rect, grounds: &[Rect]) -> Rect {
    let grounds = grounds.iter().map(|ground| (*ground, *ground));
    holding_area(rect, grounds).unwrap_or(rect)
}

/// Where a window at `rect` goes for its grip, `bar` tall, to be on one of `grounds`.
fn reachable_origin(rect: Rect, grounds: &[Rect], bar: f32) -> Pos2 {
    let grip = vec2(rect.width().min(WINDOW_KEEP_VISIBLE), bar);
    rect.grabbable(grip, grounds, ground_of(rect, grounds))
}

#[component]
fn DockSidebarSplitter(dock: State, leaf: LeafId) -> NodeId {
    let hovered = create_signal(false);
    let active = create_signal(false);
    let focused = create_signal(false);
    let state = dock.state;
    let width = dock.sidebar_target(Some(leaf));
    let narrow = dock.icon_sidebar_width;
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Splitter);
        node.set_numeric_value(f64::from(width.get()));
        node.set_min_numeric_value(f64::from(narrow.get()));
        node
    }));
    let face = dock.splitter.call(DockSplitterHandle {
        direction: Direction::Horizontal,
        hovered: hovered.read_only(),
        active: active.read_only(),
        focused: focused.read_only(),
    });
    let held: Rc<Cell<Option<(f32, Pos2, f32)>>> = Rc::new(Cell::new(None));
    let grabbed = held.clone();
    let press = beui_components_unstyled::Press::new().on_press(move |press: PointerPress| {
        let start = width.get_untracked();
        grabbed.set(Some((start, press.pos, press.pos.x)));
    });
    let gesture = beui_components_unstyled::Drag::new()
        .on_drag(move |press: PointerPress| {
            let Some((start, from, last)) = held.get() else {
                return;
            };
            let moved = press.pos.x - last;
            if moved == 0.0 {
                return;
            }
            held.set(Some((start, from, press.pos.x)));
            let next = start + (press.pos.x - from.x);
            dock.drag_edit(move |state| state.drag_sidebar(leaf, next, moved));
        })
        .press(press.on_pressed_change(active));
    let node = view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            @test_id={dock.pane_test_id("dock.sidebar", leaf)}
            focusable=true
            on_focus_change={focused}
            on_key={move |press: KeyPress| {
                if !press.pressed {
                    return false;
                }
                let icons_only = state.with_untracked(|state| state.is_icons_only(leaf));
                let stored = state.with_untracked(|state| state.sidebar_width(leaf));
                match (press.key, icons_only) {
                    (Key::ArrowLeft, true) => {}
                    (Key::ArrowLeft, false) if stored <= MIN_SIDEBAR_WIDTH.max(narrow.get_untracked()) => {
                        dock.edit(|state| state.set_icons_only(leaf, true));
                    }
                    (Key::ArrowLeft, false) => {
                        dock.edit(|state| state.set_sidebar_width(leaf, stored - SIDEBAR_STEP));
                    }
                    (Key::ArrowRight, true) => {
                        dock.edit(|state| state.set_icons_only(leaf, false));
                    }
                    (Key::ArrowRight, false) => {
                        dock.edit(|state| state.set_sidebar_width(leaf, stored + SIDEBAR_STEP));
                    }
                    _ => return false,
                }
                true
            }}
            cursor=CursorIcon::ResizeHorizontal
            capture_presses=true
            on_hover_change={hovered}
            children={face}
        />
    };
    above_embeds(node, Some(AboveEmbeds::Reaches));
    node
}

#[component]
fn DockWindowView(dock: State, surface: SurfaceId) -> NodeId {
    let frame = NodeRef::new();
    dock.windows.value().borrow_mut().insert(surface, frame);
    let held = holds_focus(frame);
    let focused = dock.focused_windows;
    create_effect(move || {
        let held = held.get();
        untrack(|| {
            if focused.with(|windows| windows.contains(&surface)) != held {
                focused.update(|windows| match held {
                    true => windows.push(surface),
                    false => windows.retain(|window| *window != surface),
                });
            }
        });
    });
    on_cleanup(move || {
        dock.windows
            .try_with(|windows| windows.borrow_mut().remove(&surface));
        if focused.is_alive() && focused.with_untracked(|windows| windows.contains(&surface)) {
            focused.update(|windows| windows.retain(|window| *window != surface));
        }
    });
    let state = dock.state;
    let hosted = dock.opens;
    let dragged = dock.dragged_window;
    on_cleanup(move || {
        if dragged.is_alive() && dragged.get_untracked().is_some_and(|(of, _)| of == surface) {
            dragged.set(None);
        }
    });
    let rect = create_memo(move || {
        let dragged = dragged.get().filter(|(dragged, _)| *dragged == surface);
        dragged
            .map(|(_, rect)| rect)
            .or_else(|| state.with(|state| state.window_rect(surface)))
            .unwrap_or(Rect::ZERO)
    });
    let area = dock.rect;
    let overshoot = create_signal(Vec2::ZERO);
    let grip_ref = NodeRef::new();
    let reach = move || grip_reach(&frame, &grip_ref);
    let placed = create_memo(move || {
        if hosted.get() {
            return rect.get();
        }
        let grounds = dock.grounds();
        let size = fitted(rect.get().size(), ground_of(rect.get(), &grounds).size());
        let rect = Rect::from_min_size(rect.get().min, size);
        let origin = reachable_origin(rect, &grounds, reach());
        Rect::from_min_size(origin, rect.size())
    });
    let shown = create_memo(move || match dock.window_leaves(surface) {
        true => 0.0,
        false => 1.0,
    });
    let outset = vec2(HANDLE_REACH, HANDLE_REACH);
    let origin = create_memo(move || match hosted.get() {
        true => pos2(HANDLE_REACH, HANDLE_REACH),
        false => area.get().min + placed.get().min.to_vec2() + overshoot.get(),
    });
    let band = store(RefCell::new(Band::new(dock.curves.pull)));
    // The band's times, on the frame clock from when the window was built.
    let started = beui_view::reactive::now();
    let bounce = create_animation(
        move |frame| {
            let band = band.value();
            let mut band = band.borrow_mut();
            let window = placed.get_untracked();
            let grounds = untrack(|| dock.grounds());
            let reach = reach();
            let limit = |origin: Pos2| {
                reachable_origin(Rect::from_min_size(origin, window.size()), &grounds, reach)
            };
            let banding = motion().animates();
            let mut origin = window.min;
            let now = frame.now.saturating_duration_since(started);
            if !band.step(now, &mut origin, limit, banding) {
                return false;
            }
            if origin != window.min {
                dock.edit(|state| {
                    state.set_window_rect(surface, Rect::from_min_size(origin, window.size()));
                });
            }
            overshoot.set(band.offset);
            band.moving()
        },
        move || {
            band.value().borrow_mut().settle();
            overshoot.set(Vec2::ZERO);
        },
    );
    let preferences = use_preferences();
    let animates = create_memo(move || preferences.get().motion.animates());
    create_effect(move || {
        if !animates.get() {
            band.value().borrow_mut().settle();
            overshoot.set(Vec2::ZERO);
        }
    });
    let at = create_memo(move || origin.get() - outset);
    let width = create_memo(move || placed.get().width());
    let height = create_memo(move || placed.get().height());
    let lined_width = create_memo(move || width.get() + LINE_REACH * 2.0);
    let lined_height = create_memo(move || height.get() + LINE_REACH * 2.0);
    let size = create_memo(move || placed.get().size() + outset * 2.0);
    let outer_width = create_memo(move || size.get().x);
    let outer_height = create_memo(move || size.get().y);
    let focused = create_memo(move || {
        state.with(|state| {
            state
                .focused_leaf()
                .and_then(|leaf| state.surface_of(leaf))
                .is_some_and(|focused| focused == surface)
        })
    });
    let title = create_memo(move || {
        state
            .with(|state| {
                state
                    .leaves(surface)
                    .first()
                    .and_then(|leaf| state.active_entry(*leaf))
            })
            .map(|entry| dock.entry_title(entry))
            .unwrap_or_default()
    });
    let window_title = create_memo(move || Some(title.get()));
    let window_notice = create_memo(move || {
        state
            .with(|state| {
                state
                    .leaves(surface)
                    .first()
                    .and_then(|leaf| state.active_tab(*leaf))
            })
            .and_then(|tab| dock.notice(tab))
    });
    let parent = dock.watch_home();
    let placement = create_memo(move || dock.placement(surface, parent.get()));
    let shown_at = StoredCell::new(None::<Pos2>);
    create_effect_on(
        move || area.get().min,
        move |&corner, was| {
            let Some(&was) = was else {
                return;
            };
            let Some(shown) = shown_at.get() else {
                return;
            };
            if was == corner || !hosted.get() {
                return;
            }
            let kept = was - corner;
            shown_at.set(Some(shown + kept));
            dock.edit(|state| {
                if let Some(rect) = state.window_rect(surface) {
                    state.set_window_rect(surface, rect.translate(kept));
                }
            });
        },
    );
    let contents = create_memo(move || {
        state.with(|state| {
            state
                .leaves(surface)
                .into_iter()
                .flat_map(|leaf| state.entries(leaf))
                .flat_map(|entry| state.standing_tabs(entry))
                .collect::<Vec<_>>()
        })
    });
    let close = Callback::new(move |()| {
        for leaf in dock.state.get_untracked().leaves(surface) {
            dock.close_leaf(leaf);
        }
    });
    let hoisted = state.with_untracked(|state| state.leaves(surface).first().copied());
    let sidebar_width = dock.sidebar_width(hoisted);
    let icons_only = dock.icons_only(hoisted);
    let menu = dock.leaf_menu(hoisted);
    let closable = dock.all_closable(move |state| state.leaves(surface));
    let overlay = NodeRef::new();
    dock.stacked.value().borrow_mut().insert(surface, overlay);
    on_cleanup(move || {
        dock.stacked
            .try_with(|stacked| stacked.borrow_mut().remove(&surface));
    });
    create_effect(move || {
        dock.state.track();
        if focused.get() {
            untrack(|| dock.restack(surface));
        }
    });
    let of_window = move |tab: TabId| contents.with_untracked(|contents| contents.contains(&tab));
    let claimed = handed_claims(dock, of_window);
    let view = view! {
        <Window
            @node_ref=&overlay
            size={size}
            at={at}
            placement={placement}
            title={window_title}
            notice={window_notice}
            on_report={move |report: WindowReport| {
                if let WindowReport::Moved { origin, .. } = report
                    && let Some(home) = window_origin(parent.get_untracked())
                {
                    let min = origin - home.to_vec2() + outset - area.get_untracked().min.to_vec2();
                    shown_at.set(Some(min));
                    dock.edit(|state| {
                        if let Some(rect) = state.window_rect(surface) {
                            state.set_window_rect(surface, Rect::from_min_size(min, rect.size()));
                        }
                    });
                }
                dock.window_reported(surface, report);
            }}
        >|handle: WindowHandle| {
            create_effect(move || {
                let min = rect.get().min;
                if !hosted.get() || shown_at.get().is_none_or(|shown| shown == min) {
                    return;
                }
                shown_at.set(Some(min));
                handle.place(WindowPlacement::Over {
                    window: parent.get_untracked(),
                    at: area.get_untracked().min + min.to_vec2() - outset,
                });
            });
            // Where the window and its press were as it was grabbed, and the grip it is resized by.
            let grabbed = StoredCell::new(None::<(Rect, Pos2, Option<Grip>)>);
            let resized = Callback::new(modifier_resize(dock, Resized::Window(surface, handle)));
            let catcher = NodeRef::new();
            let window_bar = create_signal(Area::Nowhere);
            create_effect(move || {
                let bar = catcher.try_get().and_then(|catcher| {
                    let origin = follow_window_rect(catcher)?.min.to_vec2();
                    Some(dock.window_bar(surface)?.translate(-origin))
                });
                window_bar.set(bar.map_or(Area::Nowhere, Area::Within));
            });
            let press = beui_components_unstyled::Press::new().on_press(move |press: PointerPress| {
                                                    let handed = dock.handed_to(of_window);
                                                    let carried = handed.is_some() || dock.modifier_held(press.modifiers);
                                                    let grip = handed.flatten().map(Grip::of);
                                                    let bar = grip.is_none() && (carried || dock.over_window_bar(surface, press.pos));
                                                    let moving = bar && !handle.begin_move();
                                                    if moving { bounce.stop(); }
                                                    grabbed.set(moving.then(|| {
                                                        let window = placed.get_untracked();
                                                        let dimensions = dock.rect.get_untracked().size();
                                                        let stretched = band.value().borrow_mut().grab(dimensions);
                                                        (window.translate(stretched), press.pos, None)
                                                    }));
                                                    if let Some(grip) = grip
                                                        && !handle.begin_resize(grip.edge())
                                                    {
                                                        grabbed.set(Some((placed.get_untracked(), press.pos, Some(grip))));
                                                    }
                                                    let titled = carried
                                                        || dock
                                                            .pane_rect(Tree::Surface(surface))
                                                            .is_some_and(|pane| !pane.contains(press.pos));
                                                    dock.edit(|state| {
                                                        let inside = state
                                                            .focused_leaf()
                                                            .and_then(|leaf| state.surface_of(leaf))
                                                            == Some(surface);
                                                        if inside && !titled {
                                                            return;
                                                        }
                                                        if let Some(leaf) = state.leaves(surface).first().copied() {
                                                            state.focus(leaf);
                                                        }
                                                    });
                                                    dock.raise_window(overlay);
                                                    dock.release_dialog_focus();
                                                }).listening(beui_components_unstyled::gestures::secondary_drag(resized));
            let gesture = beui_components_unstyled::Drag::new().on_drag(move |press: PointerPress| {
                                                    let Some((start, from, grip)) = grabbed.get() else {
                                                        return;
                                                    };
                                                    if let Some(grip) = grip {
                                                        let resized = grip.resized(start, press.pos - from);
                                                        dock.drag_window(surface, resized);
                                                        return;
                                                    }
                                                    let placed =
                                                        Rect::from_min_size(start.min + (press.pos - from), start.size());
                                                    let bounds = dock.rect.get_untracked().size();
                                                    let grounds = untrack(|| dock.grounds());
                                                    let origin = reachable_origin(placed, &grounds, reach());
                                                    let banding = motion().animates();
                                                    let band = band.value();
                                                    let mut band = band.borrow_mut();
                                                    band.stretch(origin, placed.min - origin, bounds, banding, press.time.saturating_duration_since(started));
                                                    overshoot.set(band.offset);
                                                    dock.drag_window(surface, Rect::from_min_size(origin, start.size()));
                                                }).press(press.on_pressed_change(move |active: bool| {
                                                    if !active {
                                                        dock.drop_window(surface, true);
                                                    }
                                                    if active || handle.is_window() {
                                                        return;
                                                    }
                                                    band.value().borrow_mut().release(beui_view::reactive::input_time().saturating_duration_since(started));
                                                    bounce.start();
                                                }));
            view! {
                <Root clear_color=Color::TRANSPARENT>
                    <Frame width=outer_width height=outer_height>
                        <Canvas>
                            <CanvasItem
                                x={HANDLE_REACH - LINE_REACH}
                                y={HANDLE_REACH - LINE_REACH}
                                width={lined_width}
                                height={lined_height}
                            >
                                <Canvas>
                                    <CanvasItem
                                        x=LINE_REACH
                                        y=LINE_REACH
                                        width={width}
                                        height={height}
                                    >
                                        <Frame
                                            @node_ref=&frame
                                            width=width
                                            height=height
                                            opacity={shown}
                                        >
                                            <Interactive
                                                presses={gesture.presses()}
                                                on_pointer={gesture.on_pointer()}
                                                @node_ref=&catcher
                                                capture_presses={window_bar}
                                                claims={claimed}
                                            >
                                                <List spacing=0.0>
                                                    <Dynamic
                                                        value={move || {
                                                            hoisted.is_some_and(|leaf| state.with(|state| state.is_vertical(leaf)))
                                                        }}
                                                    >|vertical: bool| {
                                                        let dock = dock;
                                                        let grip_face = dock.grip.call(DockGripHandle {
                                                            floating: true,
                                                            vertical,
                                                            locked: create_memo(|| false),
                                                        });
                                                        let grip_face = view! {
                                                            <GripMenu
                                                                menu={dock.menu}
                                                                vertical
                                                                icons_only
                                                                pane={GripPane { menu, closable, close }}
                                                                toggle={move || {
                                                                    if let Some(leaf) = hoisted {
                                                                        dock.toggle_vertical(leaf);
                                                                    }
                                                                }}
                                                                lock={create_memo(|| None)}
                                                                toggle_icons={move || {
                                                                    if let Some(leaf) = hoisted {
                                                                        dock.toggle_icons_only(leaf);
                                                                    }
                                                                }}
                                                                toggle_lock={|| {}}
                                                            >
                                                                {grip_face}
                                                            </GripMenu>
                                                        };
                                                        let grip_id = hoisted.map_or_else(
                                                            || "dock.window.grip".to_owned(),
                                                            |leaf| dock.pane_test_id("dock.window.grip", leaf),
                                                        );
                                                        let grip = view! {
                                                            <Interactive
                                                                @node_ref=&grip_ref
                                                                @test_id={grip_id}
                                                                cursor=CursorIcon::Grab
                                                                children={grip_face}
                                                            />
                                                        };
                                                        let tabs = hoisted.map(|leaf| {
                                                            view! {
                                                                <DockTabBar
                                                                    dock={dock}
                                                                    leaf
                                                                    vertical
                                                                    last={move || {
                                                                        let followed = closable.get() || menu.with(|menu| !menu.is_empty());
                                                                        !followed || vertical && !icons_only.get()
                                                                    }}
                                                                />
                                                            }
                                                        });
                                                        let pane = view! {
                                                            <DockTreeCanvas
                                                                dock={dock}
                                                                tree={Tree::Surface(surface)}
                                                                hoisted
                                                            />
                                                        };
                                                        let parts = ChromeParts {
                                                            window: true,
                                                            vertical,
                                                            sidebar_width,
                                                            sidebar_splitter: hoisted.filter(|_| vertical).map(|leaf| view! {
                                                                <DockSidebarSplitter
                                                                    dock={dock}
                                                                    leaf
                                                                />
                                                            }),
                                                            bar: Some(DockBarHandle {
                                                                window: true,
                                                                vertical,
                                                                icons_only,
                                                                grip: Some(grip),
                                                                tabs,
                                                                title,
                                                                beside: None,
                                                                back: hoisted.map(|leaf| dock.back_handle(leaf, None)),
                                                                closable,
                                                                menu,
                                                                close,
                                                                test_prefix: hoisted.map_or_else(
                                                                    || "dock".to_owned(),
                                                                    |leaf| dock.pane_test_id("dock", leaf),
                                                                ),
                                                            }),
                                                            bar_shown: create_memo(|| true),
                                                            leaf: hoisted,
                                                            body: pane,
                                                        };
                                                        view! {
                                                            <ListItem grow=1.0>
                                                                <DockChrome dock parts />
                                                            </ListItem>
                                                        }
                                                    }</Dynamic>
                                                </List>
                                            </Interactive>
                                        </Frame>
                                    </CanvasItem>
                                </Canvas>
                            </CanvasItem>
                            <ForEach value={GRIPS.to_vec()}>|(grip, upright): (Grip, bool)| {
                                let dock = dock;
                                let handle_rect = create_memo(move || grip.rect(upright, size.get(), dock.window_border));
                                let x = create_memo(move || handle_rect.get().min.x);
                                let y = create_memo(move || handle_rect.get().min.y);
                                let width = create_memo(move || handle_rect.get().width());
                                let height = create_memo(move || handle_rect.get().height());
                                let held: Rc<Cell<Option<(Rect, Pos2)>>> = Rc::new(Cell::new(None));
                                let pressed = held.clone();
                                let press = beui_components_unstyled::Press::new().on_press(move |press: PointerPress| {
                                                let by_host = handle.begin_resize(grip.edge());
                                                pressed.set((!by_host).then(|| (placed.get_untracked(), press.pos)));
                                                let leaf = dock.state.with_untracked(|state| {
                                                    state
                                                        .focused_leaf()
                                                        .filter(|leaf| state.surface_of(*leaf) == Some(surface))
                                                        .or_else(|| state.leaves(surface).first().copied())
                                                });
                                                if let Some(leaf) = leaf {
                                                    dock.edit(|state| state.focus(leaf));
                                                }
                                                dock.raise_window(overlay);
                                                dock.release_dialog_focus();
                                                if let Some(leaf) = leaf {
                                                    dock.chrome_pressed(leaf, None);
                                                }
                                            }).on_pressed_change(move |active: bool| {
                                                if !active {
                                                    dock.drop_window(surface, true);
                                                }
                                            });
                                let gesture = beui_components_unstyled::Drag::new().on_drag(move |press: PointerPress| {
                                                let Some((start, from)) = held.get() else {
                                                    return;
                                                };
                                                let resized = grip.resized(start, press.pos - from);
                                                dock.drag_window(surface, resized);
                                            }).press(press);
                                view! {
                                    <CanvasItem x={x} y={y} width={width} height={height}>
                                        <Interactive
                                            presses={gesture.presses()}
                                            on_pointer={gesture.on_pointer()}
                                            cursor={grip.cursor()}
                                            capture_presses=true
                                        ></Interactive>
                                    </CanvasItem>
                                }
                            }</ForEach>
                        </Canvas>
                    </Frame>
                </Root>
            }
            .child()
        }</Window>
    };
    create_effect(move || untrack(|| dock.restack(surface)));
    view
}

fn grip_reach(frame: &NodeRef, grip: &NodeRef) -> f32 {
    let reach = || {
        Some(
            grip.try_get().and_then(window_rect)?.bottom()
                - frame.try_get().and_then(window_rect)?.top(),
        )
    };
    reach().unwrap_or(0.0)
}

#[derive(Clone, Copy)]
pub struct DockApi(State);

impl DockApi {
    pub fn state(&self) -> DockState {
        self.0.state.get()
    }

    pub(crate) fn ask_bar(&self, request: DockRequest) {
        if self.0.panels.is_alive() {
            self.0.ask_bar(request);
        }
    }

    pub(crate) fn open(&self, tab: TabId, from: Option<TabId>) {
        self.0.open(tab, from);
    }

    /// Opens the list of its tabs, where it shows one at a time.
    pub(crate) fn switch(&self) {
        if self.0.mode.get_untracked() == DockMode::Stacked {
            self.0.switching.set(true);
        }
    }

    pub(crate) fn carry_lifted(&self, lifted: u64) -> Option<Carry> {
        self.0.carry_lifted(lifted)
    }

    pub(crate) fn land_in(&self, state: &mut DockState, lifted: &[TabId]) {
        self.0.land_in(state, lifted);
    }

    pub(crate) fn leave_awaited_for(&self, tab: TabId) {
        let shown = self.0.state.with_untracked(|state| state.shown_of(tab));
        self.0.await_again(|given| {
            Some(given).filter(|given| !given.asked || [tab, shown].contains(&given.tab))
        });
    }

    pub(crate) fn give_keyboard(&self, tab: TabId) {
        let shown = self.0.state.with_untracked(|state| state.shown_of(tab));
        self.0.give_keyboard(shown);
        self.0.await_again(|mut given| {
            given.asked = true;
            Some(given)
        });
    }

    pub(crate) fn keyboard_between_pages(&self, before: &DockState, after: &DockState) {
        self.0.keyboard_between_pages(before, after);
    }

    pub(crate) fn focused_dialog(&self) -> Option<TabId> {
        let focus = self.0.dialog_focus;
        focus.is_alive().then(|| focus.get()).flatten()
    }
}

/// The claims of a floating window or dialog of one of `tabs`: every press while one is
/// handed to it (`carry_window`), else those with the dock's modifiers.
fn handed_claims(dock: State, tabs: impl Fn(TabId) -> bool + 'static) -> Memo<Vec<Claim>> {
    let modified = modifier_claims(dock.drag_modifier);
    create_memo(move || match dock.handed.get() {
        Some((tab, _)) if tabs(tab) => vec![Claim::always(true)],
        _ => modified.get(),
    })
}

/// The mouse's back button over `leaf`, ahead of what its page shows, while that goes back from there.
fn goes_back_claims(dock: State, leaf: LeafId) -> Memo<Vec<Claim>> {
    let goes = create_memo(move || dock.back_over(leaf).is_some());
    create_memo(move || match goes.get() {
        true => vec![Claim::of_button(PointerButton::Back, true)],
        false => Vec::new(),
    })
}

fn modifier_claims(modifiers: Memo<Option<Modifiers>>) -> Memo<Vec<Claim>> {
    create_memo(move || {
        modifiers
            .get()
            .filter(|held| held.any())
            .map(|held| vec![Claim::holding(held, true)])
            .unwrap_or_default()
    })
}

/// How the dock's motions look: the easing gaps open and close and a sidebar
/// changes width on (`ease`), and the spring a floating window pulled past the edge comes back
/// on (`pull`). Dropped bars, reordered tabs and panes settle as `provide_settle` says.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DockCurves {
    pub ease: Easing,
    pub pull: Spring,
}

/// The chords of the dock's Next tab and Previous tab, and of Next document and Previous document in
/// a tab of several. `CTRL` (Ctrl+Tab and Ctrl+PageDown, back with Ctrl+Shift+Tab and Ctrl+PageUp) is
/// the default; a desktop, whose programs must keep those, binds `SUPER`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DockTabKeys {
    pub next: Chord,
    pub previous: Chord,
    pub next_document: Chord,
    pub previous_document: Chord,
}

impl DockTabKeys {
    pub const CTRL: Self = Self {
        next: Chord::ctrl(Key::Tab),
        previous: Chord::ctrl(Key::Tab).shift(),
        next_document: Chord::ctrl(Key::PageDown),
        previous_document: Chord::ctrl(Key::PageUp),
    };
    pub const SUPER: Self = Self {
        next: Chord::logo(Key::Tab),
        previous: Chord::logo(Key::Tab).shift(),
        next_document: Chord::logo(Key::PageDown),
        previous_document: Chord::logo(Key::PageUp),
    };
}

impl Default for DockTabKeys {
    fn default() -> Self {
        Self::CTRL
    }
}

/// The dock's tab commands as actions a palette lists. Next tab, Previous tab and Close tab answer at the
/// window, before the focused control (`.capture()`), so they work from a text input in a pane
/// and, as intercepted keys, over an embedded editor's view; but only while the focus is in this
/// dock: in its area, in one of its floating windows, or on no node of this document, where keys
/// reach it only as intercepted keys from the content of its tabs (an app's view, a program's
/// window). A modal outside the dock keeps them from switching the tab under it, and of several
/// docks the one holding the focus answers.
fn tab_actions(dock: State, keys: Prop<DockTabKeys>, area: NodeRef) {
    let in_area = holds_focus(area);
    let held = focus_held();
    let windows = dock.focused_windows;
    let focused_here = create_memo(move || {
        !held.get() || in_area.get() || windows.with(|windows| !windows.is_empty())
    });
    let several = create_memo(move || {
        dock.state.with(|state| {
            state
                .focused_leaf()
                .is_some_and(|leaf| state.entries(state.standing_leaf(leaf)).len() > 1)
        })
    });
    let walks = create_memo(move || {
        focused_here.get() && (dock.state).with(|state| state.has_neighbouring_tabs())
    });
    let documents = create_memo(move || {
        let grouped = |state: &DockState| {
            let leaf = state.focused_leaf().map(|leaf| state.standing_leaf(leaf));
            leaf.is_some_and(|leaf| state.document_group_of(leaf).is_some())
        };
        several.get() && focused_here.get() && dock.state.with(grouped)
    });
    let modifiers = held_modifiers();
    create_effect(move || {
        if !modifiers.get().command() && dock.state.with(DockState::walks_tabs) {
            dock.edit(DockState::end_walk);
        }
    });
    // Close tab closes the entry the focused pane shows, so it is enabled by that entry's tabs.
    let closable = create_memo(move || {
        let shown = || dock.shown_entry();
        focused_here.get() && shown().is_some_and(|(_, entry)| dock.entry_closable(entry))
    });
    // Bound again whenever the owner changes the chords: the effect's scope, and with it the
    // actions, is dropped on every rerun.
    create_effect(move || {
        let keys = keys.get();
        untrack(|| {
            let bind = |id, label, act: fn(&State, bool), backwards, keys, enabled| {
                Action::new(id, label, move || act(&dock, backwards))
                    .shortcut(keys)
                    .enabled(enabled)
                    .at(KeyAt::Window)
                    .capture()
                    .register();
            };
            let next = keys.next_document;
            let previous = keys.previous_document;
            bind(
                "dock.tab.next",
                "Next tab",
                State::walk,
                false,
                keys.next,
                walks,
            );
            bind(
                "dock.tab.previous",
                "Previous tab",
                State::walk,
                true,
                keys.previous,
                walks,
            );
            bind(
                "dock.document.next",
                "Next document",
                State::cycle,
                false,
                next,
                documents,
            );
            bind(
                "dock.document.previous",
                "Previous document",
                State::cycle,
                true,
                previous,
                documents,
            );
        });
    });
    Action::new("dock.tab.split-right", "Split right", move || {
        dock.split_shown(Side::Right)
    })
    .enabled(several)
    .register();
    Action::new("dock.tab.split-down", "Split down", move || {
        dock.split_shown(Side::Below)
    })
    .enabled(several)
    .register();
    let back = create_memo(move || dock.back().is_some());
    let goes_back = create_memo(move || focused_here.get() && back.get());
    // A page of a stacked dock slides away, which hears it itself (`BackSlide`).
    steps_back(
        create_memo(move || dock.mode.get() != DockMode::Stacked && back.get()),
        Callback::new(move |()| {
            dock.go_back();
        }),
    );
    Action::new("dock.back", "Back", move || {
        dock.go_back();
    })
    .shortcut(Chord::key(Key::ArrowLeft).alt())
    .enabled(goes_back)
    .at(KeyAt::Window)
    .capture()
    .register();
    Action::new("dock.tab.close", "Close tab", move || {
        if let Some((_, entry)) = untrack(|| dock.shown_entry()) {
            dock.close_entry(entry);
        }
    })
    .shortcut(Chord::ctrl(Key::W))
    .enabled(closable)
    .at(KeyAt::Window)
    .capture()
    .register();
}

/// A strip's menu of its tabs: a row for each of `entries` that calls `pick`, checked while it is
/// `shown`. The rows are made again only as `entries` changes: each follows its own tab's title and
/// icon.
fn strip_menu(
    dock: State,
    entries: Memo<Vec<Entry>>,
    shown: Memo<Option<Entry>>,
    pick: impl Fn(Entry) + Copy + 'static,
) -> Memo<Vec<MenuNode>> {
    let shown = create_selector(move || shown.get());
    create_memo(move || {
        let entries = entries.get().into_iter().enumerate();
        let rows = entries.map(|(index, entry)| {
            let id = match entry {
                Entry::Tab(tab) => format!("tab.{}", dock.test_key(tab)),
                Entry::Group(_) => format!("group.{index}"),
            };
            let title = move || dock.entry_title(entry);
            let action = Action::new(id, title, move || pick(entry))
                .glyph(move || dock.entry_icons(entry).first().copied())
                .radio(move || shown.is_selected(&Some(entry)))
                .detached();
            MenuNode::action(&action)
        });
        rows.collect()
    })
}
