//! The root's dock, which hosts the one the session's editor declares: the windows, tabs and bars
//! of a session's frame, whichever framework the editor is drawn with. It is one document over
//! every display the session shows on, in the desktop's points, drawn over the session's views,
//! whose dock's bodies show through it where it places them (`Children::place_docked`). It is
//! there while the editor declares a dock.
//!
//! Its windows and its bars go on any of the displays: be-root-desk's `Desk`, the session's window
//! manager whatever it shows.

use std::collections::{BTreeMap, HashMap, HashSet};

use be_lib_layers::{Layer, Surface};
use be_lib_ui_types::effect::EffectSlab;
use be_lib_ui_types::{ScreenInputState, WatchedScreen};
use be_root_desk::{Around, Desk};
use be_sdk_api::ChildDocks;
use be_sdk_api::shell_types::{ActionOf, DragEnd};
use be_sdk_api::{
    AnchorSpace, ChildContent, ChildId, ChildLayer, ChildMode, ChildPlacement, DockMessage,
    DockTabPath, DockUpdate, EditorInstanceId, HostTransform, Insets, Occluder, TopBar,
    Vec2 as ViewVec2,
};
use be_sdk_beui_dock::{
    BodyOf, ChildBody, DockBarRoom, Placed, RunAction, host_child, keyboard_asks, stacked, tab_menu,
};
use be_sdk_beui_root::{Canvas, CanvasPart};
use be_sdk_root::{DockAsk, Hosted, Interceptor, OUTERMOST, Piece, RootBody, WindowAsk};
use beui::dock::{
    DockBarControl, DockHostSlot, DockPaneControl, DockTabControl, dock_menu, dock_opening,
    dock_page_top, use_dock_bar, use_dock_pane, use_dock_tab,
};
use beui::dock_host::styled::{DockDisplay, DockHostLayout};
use beui::drag::{CarryId, DragPoint, Driver};
use beui::native::{Embed, EmbedSlot};
use beui::{Direction, PointerId, Sides, Vec2, WindowId};

use super::*;
use crate::{DOCK_LAYER, DOCK_SURFACE, dock_surface};

/// How much less a body's corners are rounded than what the dock clips it to, in points: it goes on
/// under the soft edge of the hole the dock's surface has for it, or a seam shows between them.
const HOLE_LAP: f32 = 1.0;

/// The document drawing the root's dock.
pub(super) struct RootDock {
    surface: BeuiSurface,
    held: Rc<Held>,
    /// Fires once `held` heard of the session's dock.
    heard: Trigger,
    around: Signal<Around>,
    /// What happened at the edges of the displays, where the host says.
    input: Signal<Option<ScreenInputState>>,
    /// The bodies that opened (`Children::take_opened_docked`) since they were first shown.
    opened: Signal<HashSet<ChildId>>,
    /// Along which direction each bar is drawn, once it is (`Children::take_turned_bars`).
    drawn: Signal<HashMap<ChildId, Direction>>,
    /// How far down each body the page starts it holds, once it holds one
    /// (`Children::take_page_tops`).
    page_tops: Signal<HashMap<ChildId, f32>>,
    layout: DockHostLayout,
    /// What an app's editor drags out of itself, carried over it as a tab to open (`Opens`).
    opening: Option<(u64, CarryId)>,
    /// Where its corner is on the desktop.
    at: Pos2,
    /// What it last had the host watch the pointer and fingers at.
    watched: WatchedScreen,
    /// While something of it keeps the keyboard, the layer that had it before and the body of its
    /// focused tab as it took it (`keyboard_over_bodies`).
    trapped: Option<(Option<LayerId>, Option<ChildId>)>,
    /// Whether a field of its own had its focus when that was last asked.
    typed: bool,
    /// What each window shows of its surface.
    pieces: Vec<Piece>,
    /// How far down the host's window what covers its pages there reaches (`over_pages`), as its
    /// last frame placed them.
    over_pages: f32,
    /// The screens its bodies ask for as its last frame placed them, and the session's app and
    /// editor.
    asks: Option<(u64, EditorInstanceId, Rc<[be_sdk_api::ScreenRequest]>)>,
    /// The slabs of effects its last frame lies on, in its surface's pixels, each with how many of
    /// its bodies lie under it.
    slabs: Vec<(usize, EffectSlab)>,
    /// Its layer as of then.
    shown: Option<Layer>,
}

#[derive(Default)]
struct Held {
    docks: Rc<RefCell<ChildDocks>>,
    bodies: RefCell<Vec<Rc<Body>>>,
    /// The id each body is placed under, by what it shows: the same each time that is built, while
    /// the session declares it.
    ids: RefCell<HashMap<DockTabPath, ChildId>>,
    /// How many ids it gave.
    given: Cell<u64>,
    /// What was picked of its tabs' menus.
    picked: RefCell<Vec<(ActionOf, String, Option<Rect>)>>,
    /// The body its dock gave the keyboard.
    asked: Cell<Option<ChildId>>,
    /// What its bars leave of each display.
    works: RefCell<BTreeMap<u32, Rect>>,
    /// What it watches the pointer and fingers at.
    watching: RefCell<WatchedScreen>,
    /// Whether a back gesture holds its page, or one called off still brings it back,
    /// or something open in it shuts out the apps beneath.
    holds_back: Cell<bool>,
}

/// A body of the dock, while it is built.
struct Body {
    id: ChildId,
    path: DockTabPath,
    slot: EmbedSlot,
    tab: Option<DockTabControl>,
    pane: Option<DockPaneControl>,
    /// Of a bar's body.
    bar: Option<DockBarControl>,
    /// Whether its tab is the dock's focused one.
    focused: Cell<bool>,
    /// How far from each of its edges the dock draws over it, as a stacked dock its bar.
    covered: ReadSignal<Sides>,
}

/// Where the menus and popovers of a body keep to, and how finely the display it is on is drawn.
struct Bounds {
    bounds: Rect,
    insets: Insets,
    raster: f32,
}

/// `body` over the whole of `rect` in the dock, whose corner is at `corner`, once it opened.
fn root_body(body: &Body, rect: Rect, corner: Vec2, bounds: Bounds) -> RootBody {
    RootBody {
        placement: ChildPlacement {
            child: body.id,
            content: ChildContent::DockTab(body.path.clone()),
            rect,
            clip: rect,
            top_bar: TopBar::Hidden,
            corner_radii: [0.0; 4],
            layer: ChildLayer::Below,
            mode: ChildMode::Live,
            intrinsic: None,
            fit: None,
            opacity: 1.0,
            dialog: None,
            docks: None,
            anchor: None,
            fullscreen: false,
            stands: 0,
            keyboard_ask: 0,
            insets: Insets::default(),
        },
        opened: true,
        inert: false,
        raster: bounds.raster,
        space: AnchorSpace {
            to_host: HostTransform {
                origin: Pos2::ZERO + corner,
                scale: ViewVec2 { x: 1.0, y: 1.0 },
            },
            bounds: bounds.bounds,
            insets: bounds.insets,
        },
    }
}

impl Held {
    fn id(&self, path: &DockTabPath) -> ChildId {
        let mut ids = self.ids.borrow_mut();
        *ids.entry(path.clone()).or_insert_with(|| {
            self.given.set(self.given.get() + 1);
            ChildId(self.given.get())
        })
    }

    /// Lets go of the id of `path`, whose body went, unless the session declares it still: declared
    /// anew it is another, of which nothing is known yet (`RootDock::drawn`).
    fn forget(&self, path: &DockTabPath) {
        let docks = self.docks.borrow();
        let declared = docks.declarations().any(|declaration| {
            declaration.bar(path).is_some()
                || declaration.dialog(path).is_some()
                || declaration.tabs.iter().any(|tab| tab.tab == *path)
                || (declaration.closed.iter()).any(|closed| closed.tab == *path)
                || (declaration.lifted.iter()).any(|lifted| lifted.tab == *path)
        });
        let shows = || self.bodies.borrow().iter().any(|body| body.path == *path);
        if !declared && !shows() {
            self.ids.borrow_mut().remove(path);
        }
    }

    /// Lets go of the ids of what the session declares no more.
    fn forget_gone(&self) {
        let docks = self.docks.borrow();
        let bodies = self.bodies.borrow();
        let mut there: HashSet<&DockTabPath> = bodies.iter().map(|body| &body.path).collect();
        for declaration in docks.declarations() {
            there.extend(declaration.tabs.iter().map(|tab| &tab.tab));
            there.extend(declaration.dialogs.iter().map(|dialog| &dialog.tab));
            there.extend(declaration.bars.iter().map(|bar| &bar.tab));
            there.extend(declaration.closed.iter().map(|closed| &closed.tab));
            there.extend(declaration.lifted.iter().map(|lifted| &lifted.tab));
        }
        self.ids.borrow_mut().retain(|path, _| there.contains(path));
    }
}

/// How far down the display `shown` what covers its pages at its top reaches, as a page itself is
/// told (`ChildPlacement::insets`). `bodies` are a dock's whose corner is at `corner`.
fn over_pages(bodies: &[RootBody], shown: &DisplayShown, corner: Pos2) -> f32 {
    let area = shown.area();
    let covered = bodies.iter().filter_map(|RootBody { placement, .. }| {
        let rect = placement.rect.translate(corner.to_vec2());
        let there = area.contains(rect.center()) && rect.top() <= shown.clear().top();
        (there && placement.insets.top > 0.0)
            .then(|| rect.top() + placement.insets.top - area.top())
    });
    covered.fold(0.0, f32::max)
}

/// What the dock is laid out over of the display `shown`: all of it while it is the only one, so
/// that its pages run on beneath what covers its edges (`covers`), and what is clear of that else.
fn laid_over(shown: &DisplayShown, alone: bool) -> Rect {
    match alone {
        true => shown.area(),
        false => shown.clear(),
    }
}

/// What the dock's document keeps its content clear of at the edges of `shown`.
fn covers(shown: &[DisplayShown]) -> Sides {
    match shown {
        [only] => only.size.safe_area,
        _ => Sides::ZERO,
    }
}

/// What the displays `shown` take of the desktop together.
fn span(shown: &[DisplayShown]) -> Rect {
    let areas = shown.iter().map(|one| laid_over(one, shown.len() == 1));
    areas
        .reduce(|whole, area| whole.union(area))
        .unwrap_or(Rect::ZERO)
}

/// What a dock over `whole` is drawn on: a surface on each display `shown`, at its own scale, laid
/// out once at the lowest of them.
fn canvas(shown: &[DisplayShown], whole: Rect) -> Canvas {
    let scales = shown.iter().map(|shown| shown.size.pixels_per_point);
    let raster = scales.reduce(f32::min).unwrap_or(1.0);
    let parts = shown.iter().map(|one| CanvasPart {
        surface: dock_surface(one.window),
        area: laid_over(one, shown.len() == 1).translate(-whole.min.to_vec2()),
        raster: one.size.pixels_per_point,
    });
    let all = CanvasPart {
        surface: DOCK_SURFACE,
        area: whole,
        raster,
    };
    Canvas {
        size: all.size(),
        raster,
        parts: parts.collect(),
    }
}

/// The displays `shown` from the corner of `whole`.
fn within(shown: &[DisplayShown], whole: Rect) -> Vec<DockDisplay> {
    let corner = whole.min.to_vec2();
    let displays = shown.iter().map(|shown| DockDisplay {
        display: shown.display,
        name: shown.id.clone(),
        screen: shown.clear().translate(-corner),
    });
    displays.collect()
}

impl RootDock {
    pub(super) fn surface(&mut self) -> &mut BeuiSurface {
        &mut self.surface
    }

    /// Lays it out over the displays `shown`, going by `around` and `input`.
    fn show_on(
        &mut self,
        shown: &[DisplayShown],
        around: Around,
        input: Option<&ScreenInputState>,
    ) {
        let whole = span(shown);
        self.at = whole.min;
        let canvas = canvas(shown, whole);
        let parts = canvas.parts.iter().zip(shown);
        self.pieces = parts
            .map(|(part, shown)| {
                let size = part.size();
                // As large as its pixels, never stretched over a fraction of one.
                let pixels = vec2(size.0 as f32, size.1 as f32);
                Piece {
                    window: shown.window,
                    surface: part.surface,
                    size,
                    area: Rect::from_min_size(
                        Pos2::ZERO + part.area.min.to_vec2() * canvas.raster,
                        pixels * (canvas.raster / part.raster),
                    ),
                }
            })
            .collect();
        if *self.surface.canvas() != canvas {
            self.surface.show_on(canvas);
        }
        self.surface.set_safe_area(covers(shown));
        let held = self.around;
        if held.with_untracked(|held| *held != around) {
            self.surface.enter(|| held.set(around));
        }
        let held = self.input;
        if held.with_untracked(|held| held.as_ref() != input) {
            self.surface.enter(|| held.set(input.cloned()));
        }
    }

    /// Has the host watch what it watches the pointer and fingers at, once that changed.
    fn watch(&mut self) {
        let watching = self.held.watching.borrow().clone();
        if watching != self.watched {
            self.watched = watching.clone();
            watch_screen(watching);
        }
    }

    /// How far down the host's window its pages there are covered.
    pub(super) fn over_pages(&self) -> f32 {
        self.over_pages
    }

    /// What its bars leave of the display `display`, on the desktop.
    pub(super) fn work(&self, display: u32) -> Option<Rect> {
        let works = self.held.works.borrow();
        let work = works.get(&display)?;
        Some(work.translate(self.at.to_vec2()))
    }

    /// Takes in what the docks have for it.
    fn hear(&mut self, updates: Vec<DockUpdate>) {
        {
            let mut docks = self.held.docks.borrow_mut();
            for update in updates {
                docks.hear(update);
            }
        }
        let heard = self.heard;
        self.surface.enter(|| heard.notify());
        self.held.forget_gone();
    }

    /// Notes the bodies `opened` as opened, for as long as the session declares them.
    fn opened(&mut self, opened: Vec<ChildId>) {
        if opened.is_empty() {
            return;
        }
        let held = self.opened;
        let ids: HashSet<ChildId> = self.held.ids.borrow().values().copied().collect();
        self.surface.enter(|| {
            held.update(|held| {
                held.extend(opened);
                held.retain(|body| ids.contains(body));
            });
        });
    }

    /// Has `held` say `told` of the bodies it names, each for as long as the session declares it.
    fn hear_of<T: 'static>(&mut self, held: Signal<HashMap<ChildId, T>>, told: Vec<(ChildId, T)>) {
        if told.is_empty() {
            return;
        }
        let ids: HashSet<ChildId> = self.held.ids.borrow().values().copied().collect();
        self.surface.enter(|| {
            held.update(|held| {
                held.extend(told);
                held.retain(|body, _| ids.contains(body));
            });
        });
    }

    /// Whether the session's editor declares a dock.
    fn declared(&self) -> bool {
        self.held.docks.borrow().declared(OUTERMOST).is_some()
    }

    fn take_messages(&self) -> Vec<DockMessage> {
        // The docks know who holds them: they need no instance named.
        let mut docks = self.held.docks.borrow_mut();
        docks.take_messages(EditorInstanceId(0))
    }

    /// Where its last frame placed its bodies, bottom first, and what it drew over them.
    fn bodies(&mut self, shown: &[DisplayShown]) -> (Vec<RootBody>, Vec<Occluder>) {
        let corner = self.at.to_vec2();
        let bodies = self.held.bodies.borrow();
        let works = self.held.works.borrow();
        let opened = self.opened;
        self.surface.read(|document| {
            let mut placed = Vec::new();
            let mut occluders = Vec::new();
            let shows = |body: &Rc<Body>| {
                let node = body.slot.node()?;
                Some((node, document.node_rect(node)?, body.slot.placement()?))
            };
            let bodies = bodies.iter().filter_map(|body| {
                let (node, rect, place) = shows(body)?;
                Some((Some(node), (node, body, rect, place)))
            });
            for part in stacked(document, WindowId::MAIN, bodies) {
                let (node, body, rect, place) = match part {
                    Placed::Cover(rect) => {
                        let after = placed.len() as u32;
                        occluders.push(Occluder { after, rect });
                        continue;
                    }
                    Placed::Child(shown) => shown,
                };
                let anchor = match body.tab {
                    None => Some(rect),
                    Some(tab) if untrack(|| tab.fullscreen()) => None,
                    Some(tab) => tab.handle().and_then(|tab| document.node_rect(tab)),
                };
                let middle = rect.center() + corner;
                let on = shown.iter().find(|shown| shown.clear().contains(middle));
                let display = on.or(shown.first());
                // What a bar opens keeps clear of every bar at the display's edges.
                let work = display
                    .filter(|_| body.tab.is_none())
                    .and_then(|shown| works.get(&shown.display));
                let bounds = work
                    .map(|work| work.translate(corner))
                    .or(display.map(DisplayShown::clear))
                    .unwrap_or(rect.translate(corner));
                let insets =
                    display.map(|shown| Insets::beside(shown.area(), shown.clear(), bounds));
                let bounds = Bounds {
                    bounds,
                    insets: insets.unwrap_or_default(),
                    raster: display.map_or(1.0, |shown| shown.size.pixels_per_point),
                };
                let shown = root_body(body, rect, corner, bounds);
                placed.push(RootBody {
                    placement: ChildPlacement {
                        clip: place.clip,
                        corner_radii: (document.round_clip_of(node).to_array())
                            .map(|radius| (radius - HOLE_LAP).max(0.0)),
                        anchor,
                        insets: Insets::between(rect, body.covered.get_untracked().inside(rect)),
                        ..shown.placement
                    },
                    opened: opened.with_untracked(|opened| opened.contains(&body.id)),
                    inert: document.is_in_inert(node),
                    ..shown
                });
            }
            (placed, occluders)
        })
    }

    /// The bars that do not show, as those of a page behind another, and that their owner laid out
    /// along another direction than they are drawn: past the corner of the desktop until they are
    /// drawn so (`Children::take_turned_bars`), so that one shows as it lies from the first frame
    /// that its page does, or until the dock waits for that no longer (`DockBarControl::direction`).
    /// `placed` are the bodies that show.
    fn turned_ahead(&self, placed: &[RootBody], raster: f32) -> Vec<RootBody> {
        let Some(declared) = self.held.docks.borrow().declared(OUTERMOST) else {
            return Vec::new();
        };
        let corner = self.at.to_vec2();
        let drawn = |body: &Body| {
            let drawn = self.drawn;
            drawn.with_untracked(|drawn| drawn.get(&body.id).copied())
        };
        let ahead = |body: &Rc<Body>| {
            let bar = declared.bar(&body.path).filter(|bar| bar.measured())?;
            let drawn = drawn(body)?;
            let turned = bar.vertical != (drawn == Direction::Vertical);
            // The dock shows it as it is drawn for as long as it waits.
            let waits = untrack(|| body.bar.is_some_and(|bar| bar.direction() == drawn));
            if !turned || !waits || placed.iter().any(|shown| shown.placement.child == body.id) {
                return None;
            }
            let rect = Rect::from_min_size(Pos2::ZERO - corner - bar.size, bar.size);
            let bounds = Bounds {
                bounds: rect.translate(corner),
                insets: Insets::default(),
                raster,
            };
            Some(root_body(body, rect, corner, bounds))
        };
        self.held.bodies.borrow().iter().filter_map(ahead).collect()
    }

    /// Where the keyboard, now in `focused`, goes if something the dock opened over its bodies (a tab's
    /// menu, or its page's) opened or closed since this was last asked. The press that opened it left the keyboard
    /// where it was, and as it closes that gets it back, unless the dock's focused tab is another by
    /// then (what a row of the menu did put it there), whose body `children` are asked to
    /// give it. Neither gets it if the keyboard went elsewhere, or a field of the dock's own has it.
    pub(super) fn keyboard_over_bodies(
        &mut self,
        focused: Option<LayerId>,
        children: &mut be_sdk_root::Children,
    ) -> Option<LayerId> {
        // A button that opened a menu has the dock's focus again as it closes, but had the keyboard
        // only if the dock did: a field that a row of it opened keeps it.
        let (traps, types) = self.surface.read(|document| {
            let traps = document.layers().takes_keyboard();
            (traps, document.focused_ime_area().is_some())
        });
        let shown = self
            .held
            .bodies
            .borrow()
            .iter()
            .find(|body| body.focused.get())
            .map(|body| body.id);
        let began = !std::mem::replace(&mut self.typed, types) && types;
        if traps {
            children.focus_docked(None);
            let opened = self.trapped.is_none();
            self.trapped.get_or_insert((focused, shown));
            return opened.then_some(DOCK_LAYER);
        }
        // A field of its own that opened (a tab's name edited in it) takes it from the page that the
        // press which opened it gave it.
        if began {
            children.focus_docked(None);
            if focused != Some(DOCK_LAYER) {
                self.trapped = None;
                return Some(DOCK_LAYER);
            }
        }
        let (before, shown_before) = self.trapped.take()?;
        // One of the dock's own that had it, as a button gone to by Tab, has it again.
        if focused != Some(DOCK_LAYER) || before == Some(DOCK_LAYER) || types {
            return None;
        }
        let within = before.and_then(|before| children.docked_into(before));
        if shown.is_some() && shown != within && (shown != shown_before || before.is_none()) {
            children.focus_docked(shown);
            return None;
        }
        before
    }

    /// Does with the window showing `body` what `act` does with its tab.
    fn with_tab(&mut self, body: ChildId, act: impl FnOnce(DockTabControl)) {
        let bodies = self.held.bodies.borrow();
        let held = bodies.iter().find(|held| held.id == body);
        let tab = held.and_then(|held| held.tab);
        drop(bodies);
        if let Some(tab) = tab {
            self.surface.enter(|| act(tab));
        }
    }

    /// The keyboard went into the body `into`: its dock shows its tab, and brings its window to
    /// the front.
    pub(super) fn focused_into(&mut self, into: ChildId) {
        let bodies = self.held.bodies.borrow();
        let Some(body) = bodies.iter().find(|body| body.id == into).cloned() else {
            return;
        };
        drop(bodies);
        self.surface.enter(|| {
            if let Some(pane) = body.pane {
                pane.focus();
            }
            if let Some(tab) = body.tab {
                tab.content_focused();
            }
        });
    }

    pub(super) fn layer(&self) -> Layer {
        self.surface.layer(DOCK_LAYER, self.at)
    }

    /// The slabs of effects `layer`'s surface lies on, each with how many of its bodies lie under
    /// it.
    pub(super) fn slabs(&self) -> &[(usize, EffectSlab)] {
        &self.slabs
    }

    fn keep_slabs(&mut self) {
        let bodies = self.held.bodies.borrow();
        // Those `bodies` places, which the slabs lie among.
        let slabs = self.surface.slabs(|document| {
            let shown = bodies.iter().filter(|body| body.slot.placement().is_some());
            let nodes = shown.filter_map(|body| body.slot.node());
            let placed = nodes.filter(|node| document.node_rect(*node).is_some());
            placed.collect()
        });
        if self.slabs != slabs {
            be_sdk_root::changed();
            self.slabs = slabs;
        }
    }

    /// When it wants its next frame.
    pub(super) fn next(&self) -> Option<Duration> {
        self.surface.next()
    }

    pub(super) fn painted(&self) -> Vec<(u64, Painting)> {
        self.surface.paintings()
    }

    /// What each window shows of its surface.
    pub(super) fn pieces(&self) -> Vec<Piece> {
        self.pieces.clone()
    }

    /// The input method's area while `layer`, showing it, has the focus.
    pub(super) fn ime(&self, layer: &Layer) -> Option<be_lib_ui_types::ImeArea> {
        self.surface.ime(layer)
    }

    /// The view its focused tab shows, if one is.
    pub(super) fn front(&self) -> Option<DockTabPath> {
        let bodies = self.held.bodies.borrow();
        let front = bodies.iter().find(|body| body.focused.get());
        front.map(|body| body.path.clone())
    }

    /// The chords it takes ahead of the apps in its bodies, and whether it goes back
    /// (`Embedding::intercept_by`).
    pub(super) fn interceptor(&mut self) -> Interceptor {
        let requests = self.surface.requests();
        Interceptor {
            layer: DOCK_LAYER,
            surface: Surface::Root(DOCK_SURFACE),
            chords: requests.intercepted_keys.clone(),
            handles_back: requests.handles_back,
            carries: self.surface.read(|document| document.dragging()),
            holds_back: self.held.holds_back.get(),
        }
    }
}

impl RootDock {
    /// Whether the dock takes what an app's editor drags out of itself, numbered `lifted`, where `at` is
    /// on the desktop.
    fn opens_over(&mut self, lifted: u64, at: Pos2, modifiers: Modifiers) -> bool {
        let point = DragPoint::at(at - self.at.to_vec2(), modifiers);
        let point = point.in_window(WindowId::MAIN).by(PointerId::Arriving);
        let (layout, held) = (self.layout, self.opening);
        self.opening = self.surface.enter(|| {
            let board = drag_board();
            let carried = held
                .map(|(_, carry)| carry)
                .filter(|carry| board.holds(*carry));
            let carried = carried.or_else(|| board.lift(layout.carry_lifted(lifted)?, point));
            board.track(point, &order_of);
            carried.map(|carry| (lifted, carry))
        });
        self.takes_opening()
    }

    /// Whether what `opens_over` carries is over a place of the dock's.
    fn takes_opening(&mut self) -> bool {
        let opening = self.opening;
        self.surface.enter(|| {
            let frame = opening.and_then(|(_, carry)| drag_board().frame(carry));
            frame.is_some_and(|frame| frame.chosen.is_some())
        })
    }

    /// Lets go of what `opens_over` carries: what became of it, `dropped` on a place of the dock's.
    fn opens_no_more(&mut self, dropped: bool) -> DragEnd {
        let taken = dropped && self.takes_opening();
        let opening = self.opening.take();
        if opening.is_some() {
            self.surface.enter(|| {
                drag_board().release(PointerId::Arriving, !dropped, &order_of);
            });
        }
        let asked = opening.is_some_and(|(lifted, _)| self.layout.asks_for(lifted));
        match (taken, asked) {
            (true, true) => DragEnd::Opened,
            (true, false) => DragEnd::Taken,
            (false, _) => DragEnd::PutDown,
        }
    }
}

/// Where the board's nodes are in what is painted.
fn order_of(node: NodeId) -> (Vec<usize>, WindowId) {
    beui::native::with_document(|document| (document.paint_order(node), document.window_of(node)))
}

/// The root's dock as what opens what an app's editor drags out of itself.
pub(super) struct DockOpens(pub(super) Rc<RefCell<Option<RootDock>>>);

impl be_sdk_root::Opens for DockOpens {
    fn over(&self, lifted: u64, at: Pos2, modifiers: Modifiers) -> bool {
        let mut dock = self.0.borrow_mut();
        dock.as_mut()
            .is_some_and(|dock| dock.opens_over(lifted, at, modifiers))
    }

    fn end(&self, dropped: bool) -> DragEnd {
        let mut dock = self.0.borrow_mut();
        dock.as_mut()
            .map_or(DragEnd::PutDown, |dock| dock.opens_no_more(dropped))
    }
}

impl Drop for RootDock {
    fn drop(&mut self) {
        let nothing = WatchedScreen::default();
        if self.watched != nothing {
            watch_screen(nothing);
        }
    }
}

/// Has the host watch the pointer and fingers at `watched` alone.
fn watch_screen(watched: WatchedScreen) {
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = host::watch_screen(watched).await;
    });
}

impl Root {
    /// Notes which display the pointer is on, for the frame it asks for once that changes to tell
    /// the session's dock.
    pub(super) fn follow_pointer(&self) {
        let pointer = self.embedding.borrow().pointer();
        let windows = self.windows.borrow();
        let on = pointer.and_then(|at| windows.iter().find(|shown| shown.area().contains(at)));
        let pointed = on.map(|shown| shown.display);
        if self.pointed.replace(pointed) != pointed {
            self.redraw.ask();
        }
    }

    /// What the root's dock goes by while the session `hosted` shows on `shown`.
    fn around(&self, hosted: &Hosted, shown: &[DisplayShown]) -> Around {
        let whole = span(shown);
        Around {
            displays: within(shown, whole),
            corner: whole.min + self.displays.borrow().origin(),
            pointed: self.pointed.get(),
            programs: hosted.hosts_windows,
            keeps_super: self.core.borrow().host.keeps_super,
            locked: self.lock.borrow().is_some(),
        }
    }

    /// Makes the root's dock for the session `hosted`, on `shown`.
    fn make_dock(
        &self,
        beui: &BeuiRoot,
        hosted: &Hosted,
        shown: &[DisplayShown],
    ) -> Result<RootDock, String> {
        let around = self.around(hosted, shown);
        let held = Rc::new(Held::default());
        let whole = span(shown);
        let made = Rc::new(Cell::new(None));
        let (making, desk) = (Rc::clone(&made), Rc::clone(&held));
        let mut surface = BeuiSurface::over(
            beui,
            DOCK_SURFACE,
            canvas(shown, whole),
            self.redraw.heeds(),
            move || {
                let heard = create_trigger();
                let around = create_signal(around);
                let input = create_signal(None);
                let opened = create_signal(HashSet::new());
                let drawn = create_signal(HashMap::default());
                let page_tops = create_signal(HashMap::default());
                let layout = DockHostLayout::new();
                making.set(Some((
                    heard, around, input, opened, drawn, page_tops, layout,
                )));
                view! {
                    <Root clear_color=ColorRole::None>
                        <SessionDesk layout held={desk} heard around input opened drawn page_tops />
                    </Root>
                }
            },
        )?;
        surface.hand_tab_on();
        surface.set_safe_area(covers(shown));
        let (heard, around, input, opened, drawn, page_tops, layout) =
            made.get().ok_or("the root's dock was not built")?;
        Ok(RootDock {
            surface,
            held,
            heard,
            around,
            input,
            opened,
            drawn,
            page_tops,
            layout,
            opening: None,
            at: whole.min,
            watched: WatchedScreen::default(),
            trapped: None,
            typed: false,
            pieces: Vec::new(),
            over_pages: 0.0,
            asks: None,
            slabs: Vec::new(),
            shown: None,
        })
    }

    /// Runs the root's dock for the session `hosted` shown on `shown`, and has `children` ask its
    /// editor for the views of the bodies the dock places, the screens answered.
    pub(super) fn place_dock(
        &self,
        hosted: &Hosted,
        children: &mut be_sdk_root::Children,
        shown: &[DisplayShown],
    ) -> Rc<[be_sdk_api::ScreenRequest]> {
        let mut dock = self.dock.borrow_mut();
        let Some(dock) = &mut *dock else {
            return children.place_docked(hosted, Vec::new(), Vec::new()).into();
        };
        let around = self.around(hosted, shown);
        dock.show_on(shown, around, self.screen_input.borrow().as_ref());
        dock.surface.host_effect(be_sdk_root::settings::effect());
        // Whatever moves its bodies has it run a frame.
        let still = !dock.surface.wants_frame();
        dock.surface.frame();
        if !still {
            dock.keep_slabs();
        }
        // Before what was picked, so that what that opens gives the keyboard back there.
        if let Some(body) = dock.held.asked.take() {
            children.focus_docked(Some(body));
        }
        for (of, id, anchor) in dock.held.picked.take() {
            if let ActionOf::DockTab(tab) = of {
                children.pick_docked(&hosted.app, tab.tab, id, anchor);
            }
        }
        dock.watch();
        let said = dock.take_messages();
        children.hear_root_dock(said);
        let (app, editor) = (hosted.app.instance(), hosted.editor);
        if let Some((of, by, asks)) = &dock.asks
            && still
            && (*of, *by) == (app, editor)
        {
            return Rc::clone(asks);
        }
        let layer = dock.layer();
        if dock.shown.as_ref() != Some(&layer) {
            be_sdk_root::changed();
            dock.shown = Some(layer);
        }
        let (mut bodies, occluders) = dock.bodies(shown);
        dock.over_pages = shown
            .first()
            .map_or(0.0, |main| over_pages(&bodies, main, dock.at));
        let raster = shown
            .first()
            .map_or(1.0, |shown| shown.size.pixels_per_point);
        bodies.extend(dock.turned_ahead(&bodies, raster));
        let asks: Rc<[_]> = children.place_docked(hosted, bodies, occluders).into();
        dock.asks = Some((app, editor, Rc::clone(&asks)));
        asks
    }

    /// Has the root's dock do what the program windows in its bodies asked: move or resize them
    /// by the press each holds, which it goes on with, open their tabs' menus, and hide them.
    /// Answers what the root hears of it.
    pub(super) fn serve_windows(
        &self,
        children: &mut be_sdk_root::Children,
        embedding: &mut be_sdk_root::Embedding,
    ) -> Vec<be_sdk_root::Delivery> {
        let mut dock = self.dock.borrow_mut();
        let Some(dock) = &mut *dock else {
            return Vec::new();
        };
        let mut told = Vec::new();
        for DockAsk { layer, body, ask } in children.take_dock_asks() {
            match ask {
                WindowAsk::Carry(edge) => {
                    let carry = || dock.with_tab(body, |tab| tab.carry_window(edge));
                    told.extend(embedding.hand_over(layer, DOCK_LAYER, carry));
                }
                WindowAsk::Menu(at) => {
                    let at = at - dock.at.to_vec2();
                    dock.with_tab(body, |tab| tab.open_menu(at));
                }
                WindowAsk::Hide => dock.with_tab(body, |tab| tab.hide_window()),
            }
        }
        told
    }

    /// Hands the root's dock which of its bodies opened and what the docks have for it, made once
    /// the session's editor declares one and let go once it declares none. Whether it heard
    /// something, and so may place its bodies elsewhere.
    pub(super) fn hear_dock(
        &self,
        hosted: &Hosted,
        children: &mut be_sdk_root::Children,
        shown: &[DisplayShown],
    ) -> bool {
        let bars = children.take_turned_bars();
        let turned = !bars.is_empty();
        if let Some(dock) = &mut *self.dock.borrow_mut() {
            dock.opened(children.take_opened_docked());
            dock.hear_of(dock.page_tops, children.take_page_tops());
            dock.hear_of(dock.drawn, bars);
        }
        let updates = children.take_dock_updates();
        if updates.is_empty() {
            return turned;
        }
        let mut dock = self.dock.borrow_mut();
        if dock.is_none()
            && let Some(beui) = &*self.beui.borrow()
        {
            let made = self.make_dock(beui, hosted, shown);
            *dock = Some(made.expect("the root draws its dock with beui"));
        }
        if let Some(held) = &mut *dock {
            held.hear(updates);
            if !held.declared() {
                *dock = None;
            }
        }
        true
    }
}

/// The desk the session's dock is on.
#[component]
fn SessionDesk(
    layout: DockHostLayout,
    held: Rc<Held>,
    heard: Trigger,
    around: Signal<Around>,
    input: Signal<Option<ScreenInputState>>,
    opened: Signal<HashSet<ChildId>>,
    drawn: Signal<HashMap<ChildId, Direction>>,
    page_tops: Signal<HashMap<ChildId, f32>>,
) -> NodeId {
    let (told, watching) = (Rc::clone(&held), Rc::clone(&held));
    let on_works = Callback::new(move |works| *told.works.borrow_mut() = works);
    let on_watch = Callback::new(move |watched| *watching.watching.borrow_mut() = watched);
    let holding = Rc::clone(&held);
    let on_hold = Callback::new(move |holds| holding.holds_back.set(holds));
    view! {
        <Desk layout around input on_works on_watch on_hold>
            <SessionDock held heard opened drawn page_tops />
        </Desk>
    }
}

/// The dock the session's editor declares, in place of a `Docking`.
#[component]
fn SessionDock(
    held: Rc<Held>,
    heard: Trigger,
    opened: Signal<HashSet<ChildId>>,
    drawn: Signal<HashMap<ChildId, Direction>>,
    page_tops: Signal<HashMap<ChildId, f32>>,
) -> NodeId {
    let link = use_context::<DockHostSlot>()
        .and_then(|slot| slot.claim())
        .expect("a DockHost offers its slot");
    let picking = Rc::clone(&held);
    let run: RunAction = Rc::new(move |of, id, anchor| {
        picking.picked.borrow_mut().push((of, id, anchor));
    });
    let docks = Rc::clone(&held.docks);
    let hosting = Rc::clone(&docks);
    let body = RenderFn::new(move |ChildBody { shown, of, .. }: ChildBody| {
        if of == BodyOf::Tab {
            dock_menu(tab_menu(
                Rc::clone(&docks),
                heard,
                Rc::clone(&run),
                shown.clone(),
            ));
        }
        let Some((_, path)) = shown.clone() else {
            return view! {
                <Frame />
            };
        };
        let held = Rc::clone(&held);
        let id = held.id(&path);
        let body = view! {
            <DockBody held path opened page_tops />
        };
        match (of, shown) {
            (BodyOf::Bar, Some(shown)) => {
                let docks = Rc::clone(&docks);
                let drawn = create_memo(move || drawn.with(|drawn| drawn.get(&id).copied()));
                view! {
                    <DockBarRoom docks heard shown body drawn={Some(drawn)} />
                }
            }
            _ => body,
        }
    });
    let child = create_signal(Some(OUTERMOST)).read_only();
    host_child(hosting, heard, child, Rc::clone(&link), body);
    link.view().unwrap_or_else(|| {
        view! {
            <Frame />
        }
    })
}

/// The place of the session's editor's view `path`, which shows through the document.
#[component]
fn DockBody(
    held: Rc<Held>,
    path: DockTabPath,
    opened: Signal<HashSet<ChildId>>,
    page_tops: Signal<HashMap<ChildId, f32>>,
) -> NodeId {
    let slot = EmbedSlot::new();
    let id = held.id(&path);
    let tab = use_dock_tab();
    let covered = create_signal(Sides::ZERO);
    dock_page_top(create_memo(move || {
        let top = page_tops.with(|tops| tops.get(&id).copied().unwrap_or(0.0));
        (top - covered.get().top).max(0.0)
    }));
    let body = Rc::new(Body {
        covered: covered.read_only(),
        id,
        path,
        slot,
        tab,
        pane: use_dock_pane(),
        bar: use_dock_bar(),
        focused: Cell::new(false),
    });
    if let Some(tab) = tab {
        let body = Rc::clone(&body);
        create_effect(move || body.focused.set(tab.focused()));
    }
    dock_opening(create_memo(move || {
        opened.with(|opened| !opened.contains(&id))
    }));
    held.bodies.borrow_mut().push(Rc::clone(&body));
    if let Some(tab) = tab {
        let held = Rc::clone(&held);
        let asks = keyboard_asks(tab, create_memo(|| true), || false);
        create_effect(move || {
            if asks.get() > 0 {
                held.asked.set(Some(id));
            }
        });
    }
    on_cleanup(move || {
        let mut bodies = held.bodies.borrow_mut();
        bodies.retain(|built| !Rc::ptr_eq(built, &body));
        drop(bodies);
        held.forget(&body.path);
    });
    let embed = view! {
        <Embed slot />
    };
    // The room around a bar is its own to keep.
    match use_dock_bar() {
        Some(_) => embed,
        None => view! {
            <beui::canvas::Bleed on_insets={covered}>{embed}</beui::canvas::Bleed>
        },
    }
}
