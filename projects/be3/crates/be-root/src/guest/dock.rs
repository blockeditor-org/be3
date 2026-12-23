//! The root's dock, which hosts the one the session's editor declares: the windows, tabs and bars
//! of a session's frame, whichever framework the editor is drawn with. It is one document over
//! every display the session shows on, in the desktop's points, drawn over the session's views,
//! whose dock's bodies show through it where it places them (`Children::place_docked`). It is
//! there while the editor declares a dock.

use std::collections::HashMap;

use be_lib_layers::{Layer, Surface};
use be_sdk_api::ChildDocks;
use be_sdk_api::shell_types::ActionOf;
use be_sdk_api::{
    AnchorSpace, ChildContent, ChildId, ChildLayer, ChildMode, ChildPlacement, DockDeclaration,
    DockHold, DockMessage, DockRequest, DockTabPath, DockUpdate, EditorInstanceId, HostTransform,
    Occluder, TopBar, Vec2 as ViewVec2, ViewId, ViewRef,
};
use be_sdk_beui_dock::{
    BodyOf, ChildBody, DockBarRoom, HostsChildren, Placed, RunAction, host_child, keyboard_asks,
    stacked, tab_menu,
};
use be_sdk_root::{Hosted, Interceptor, OUTERMOST, RootBody};
use beui::WindowId;
use beui::dock::{
    DockHostSlot, DockPaneControl, DockTabControl, dock_menu, use_dock_pane, use_dock_tab,
};
use beui::dock_host::styled::{DockHost, DockHostLayout};
use beui::native::{Embed, EmbedSlot};

use super::*;
use crate::DOCK_SURFACE;

/// The document drawing the root's dock.
pub(super) struct RootDock {
    surface: BeuiSurface,
    held: Rc<Held>,
    /// Fires once `held` heard of the session's dock.
    heard: Trigger,
    /// The displays it shows on, from its own corner.
    displays: Signal<Vec<Rect>>,
    /// Where that corner is on the desktop.
    at: Pos2,
}

#[derive(Default)]
struct Held {
    docks: RefCell<ChildDocks>,
    bodies: RefCell<Vec<Rc<Body>>>,
    /// The id each body is placed under, by what it shows.
    ids: RefCell<HashMap<DockTabPath, ChildId>>,
    /// What was picked of its tabs' menus.
    picked: RefCell<Vec<(ActionOf, String)>>,
    /// The body its dock gave the keyboard.
    asked: Cell<Option<ChildId>>,
}

/// A body of the dock, while it is built.
struct Body {
    id: ChildId,
    path: DockTabPath,
    slot: EmbedSlot,
    tab: Option<DockTabControl>,
    pane: Option<DockPaneControl>,
}

impl HostsChildren for Held {
    fn declared(&self, child: ChildId) -> Option<DockDeclaration> {
        self.docks.borrow().declared(child).cloned()
    }

    fn take_requests(
        &self,
        child: ChildId,
        take: &mut dyn FnMut(&[ChildId], &DockRequest) -> bool,
    ) {
        ChildDocks::take_requests(&self.docks, child, take);
    }

    fn host(&self, child: ChildId, hold: DockHold) {
        self.docks.borrow_mut().host(child, hold);
    }

    fn close(&self, child: ChildId, tab: DockTabPath) {
        self.docks.borrow_mut().close(child, tab);
    }
}

impl Held {
    fn id(&self, path: &DockTabPath) -> ChildId {
        let mut ids = self.ids.borrow_mut();
        let next = ChildId(ids.len() as u64 + 1);
        *ids.entry(path.clone()).or_insert(next)
    }
}

/// What the displays `shown` take of the desktop together, and the most pixels a point any has.
fn span(shown: &[DisplayShown]) -> (Rect, f32) {
    let areas = shown.iter().map(DisplayShown::area);
    let whole = areas
        .reduce(|whole, area| whole.union(area))
        .unwrap_or(Rect::ZERO);
    let raster = shown
        .iter()
        .map(|shown| shown.size.pixels_per_point)
        .fold(0.0, f32::max);
    (whole, raster)
}

fn pixels(area: Rect, raster: f32) -> (u32, u32) {
    let side = |length: f32| ((length * raster).round() as u32).max(1);
    (side(area.width()), side(area.height()))
}

/// The areas of `shown` from the corner of `whole`.
fn within(shown: &[DisplayShown], whole: Rect) -> Vec<Rect> {
    let areas = shown.iter().map(DisplayShown::area);
    areas
        .map(|area| area.translate(-whole.min.to_vec2()))
        .collect()
}

impl RootDock {
    fn new(
        beui: &BeuiRoot,
        shown: &[DisplayShown],
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let held = Rc::new(Held::default());
        let (whole, raster) = span(shown);
        let displays = within(shown, whole);
        let made = Rc::new(Cell::new(None));
        let (making, hosted) = (Rc::clone(&made), Rc::clone(&held));
        let mut surface = BeuiSurface::new(
            beui,
            OwnSurface::new(DOCK_SURFACE, pixels(whole, raster)),
            raster,
            wake,
            move || {
                let heard = create_trigger();
                let displays = create_signal(displays);
                making.set(Some((heard, displays)));
                view! {
                    <Root clear_color=ColorRole::None>
                        <Desk held={hosted} heard displays />
                    </Root>
                }
            },
        )?;
        surface.hand_tab_on();
        let (heard, displays) = made.get().ok_or("the root's dock was not built")?;
        Ok(Self {
            surface,
            held,
            heard,
            displays,
            at: whole.min,
        })
    }

    pub(super) fn surface(&mut self) -> &mut BeuiSurface {
        &mut self.surface
    }

    /// Lays it out over the displays `shown`.
    fn show_on(&mut self, shown: &[DisplayShown]) {
        let (whole, raster) = span(shown);
        let size = pixels(whole, raster);
        self.at = whole.min;
        if self.surface.size() != (size, raster) {
            self.surface.resize(size, raster);
        }
        let areas = within(shown, whole);
        let displays = self.displays;
        if displays.with_untracked(|held| *held != areas) {
            self.surface.enter(|| displays.set(areas));
        }
    }

    /// Takes in what the docks have for it.
    fn hear(&mut self, updates: Vec<DockUpdate>) {
        {
            let mut docks = self.held.docks.borrow_mut();
            for update in updates {
                match update {
                    DockUpdate::Child(child) => docks.hear_child(child),
                    DockUpdate::ChildRequest(request) => docks.hear_request(request),
                    DockUpdate::Hosted(_) | DockUpdate::Close(_) => {}
                }
            }
        }
        let heard = self.heard;
        self.surface.enter(|| heard.notify());
    }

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
        let bodies = self.held.bodies.borrow().clone();
        self.surface.read(|document| {
            let mut placed = Vec::new();
            let mut occluders = Vec::new();
            let shows = |body: &Rc<Body>| {
                let node = body.slot.node()?;
                Some((node, document.node_rect(node)?, body.slot.placement()?))
            };
            let bodies = bodies.into_iter().filter_map(|body| {
                let (node, rect, place) = shows(&body)?;
                Some((Some(node), (body, rect, place)))
            });
            for part in stacked(document, WindowId::MAIN, bodies) {
                let (body, rect, place) = match part {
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
                let display = shown
                    .iter()
                    .find(|shown| shown.area().contains(middle))
                    .or(shown.first());
                let bounds = display.map_or(rect.translate(corner), DisplayShown::area);
                placed.push(RootBody {
                    placement: ChildPlacement {
                        child: body.id,
                        content: ChildContent::DockTab(body.path.clone()),
                        rect,
                        clip: place.clip,
                        own_frame: false,
                        top_bar: TopBar::Hidden,
                        corner_radius: place.radius,
                        layer: ChildLayer::Below,
                        mode: ChildMode::Live,
                        intrinsic: None,
                        fit: None,
                        rotation: 0.0,
                        opacity: 1.0,
                        follows_view: false,
                        dialog: None,
                        docks: None,
                        anchor,
                        fullscreen: false,
                        keyboard_ask: 0,
                    },
                    raster: display.map_or(1.0, |shown| shown.size.pixels_per_point),
                    space: AnchorSpace {
                        to_host: HostTransform {
                            origin: Pos2::ZERO + corner,
                            scale: ViewVec2 { x: 1.0, y: 1.0 },
                        },
                        bounds,
                    },
                });
            }
            (placed, occluders)
        })
    }

    /// Whether something it opened over its bodies keeps the keyboard (a tab's menu, whose
    /// button's press also gave the tab the keyboard).
    pub(super) fn traps_keyboard(&mut self) -> bool {
        self.surface
            .read(|document| document.layers().takes_keyboard())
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
        let mut layer = self.surface.layer(DOCK_LAYER, self.at);
        layer.input = LayerInput {
            hit: Area::Whole,
            ..LayerInput::default()
        };
        layer
    }

    /// When it wants its next frame.
    pub(super) fn next(&self) -> Option<Duration> {
        self.surface.next()
    }

    pub(super) fn painted(&self) -> Option<(u64, Painting)> {
        Some((u64::from(DOCK_SURFACE), self.surface.painting()?))
    }

    /// The input method's area while `layer`, showing it, has the focus.
    pub(super) fn ime(&self, layer: &Layer) -> Option<be_lib_ui_types::ImeArea> {
        self.surface.ime(layer)
    }

    /// The chords it takes ahead of the apps in its bodies (`Embedding::intercept_by`).
    pub(super) fn interceptor(&self) -> Interceptor {
        Interceptor {
            layer: DOCK_LAYER,
            surface: Surface::Root(DOCK_SURFACE),
            chords: self.surface.requests().intercepted_keys.clone(),
        }
    }
}

impl Root {
    /// Runs the root's dock for the session `hosted` shown on `shown`, and has `children` ask its
    /// editor for the views of the bodies the dock places, the screens answered.
    pub(super) fn place_dock(
        &self,
        hosted: &Hosted,
        children: &mut be_sdk_root::Children,
        shown: &[DisplayShown],
    ) -> Vec<be_sdk_api::ScreenRequest> {
        let mut dock = self.dock.borrow_mut();
        let Some(dock) = &mut *dock else {
            return children.place_docked(&hosted.app, hosted.editor, Vec::new(), Vec::new());
        };
        dock.show_on(shown);
        dock.surface
            .frame()
            .expect("the root draws its dock with beui");
        for (of, id) in dock.held.picked.take() {
            if let ActionOf::DockTab(tab) = of {
                let view = ViewRef {
                    instance: hosted.editor,
                    view: ViewId(tab.tab.tab),
                };
                hosted.app.pick_menu(view, id, None);
            }
        }
        if let Some(body) = dock.held.asked.take() {
            children.focus_docked(Some(body));
        }
        children.hear_root_dock(dock.take_messages());
        let (bodies, occluders) = dock.bodies(shown);
        children.place_docked(&hosted.app, hosted.editor, bodies, occluders)
    }

    /// Hands the root's dock what the docks have for it, made once the session's editor declares
    /// one and let go once it declares none. Whether it heard something, and so may place its
    /// bodies elsewhere.
    pub(super) fn hear_dock(
        &self,
        children: &mut be_sdk_root::Children,
        shown: &[DisplayShown],
    ) -> bool {
        let updates = children.take_dock_updates();
        if updates.is_empty() {
            return false;
        }
        let mut dock = self.dock.borrow_mut();
        if dock.is_none()
            && let Some(beui) = &*self.beui.borrow()
        {
            let waker = self.waker.clone();
            let made = RootDock::new(beui, shown, move || waker.wake());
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

/// The dock on the displays it shows on.
#[component]
fn Desk(held: Rc<Held>, heard: Trigger, displays: Signal<Vec<Rect>>) -> NodeId {
    let layout = DockHostLayout::new();
    let area = create_memo(move || {
        displays.with(|displays| displays.first().copied().unwrap_or(Rect::ZERO))
    });
    view! {
        <OnDisplay area>
            <DockHost layout @test_id={"root.dock"}>
                <SessionDock held heard />
            </DockHost>
        </OnDisplay>
    }
}

/// Its children over `area` of the document.
#[component]
fn OnDisplay(area: Memo<Rect>, children: Child) -> NodeId {
    let size = |length: f32| Length::Size(Size::Custom(length));
    view! {
        <List spacing=Space::None align=Align::Start>
            <Frame height={move || size(area.get().min.y)} />
            <List direction=Direction::Horizontal spacing=Space::None align=Align::Start>
                <Frame width={move || size(area.get().min.x)} />
                <Frame
                    width={move || size(area.get().width())}
                    height={move || size(area.get().height())}
                >
                    {children}
                </Frame>
            </List>
        </List>
    }
}

/// The dock the session's editor declares, in place of a `Docking`.
#[component]
fn SessionDock(held: Rc<Held>, heard: Trigger) -> NodeId {
    let link = use_context::<DockHostSlot>()
        .and_then(|slot| slot.claim())
        .expect("a DockHost offers its slot");
    let picking = Rc::clone(&held);
    let run: RunAction = Rc::new(move |of, id| picking.picked.borrow_mut().push((of, id)));
    let docks: Rc<dyn HostsChildren> = held.clone();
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
        let body = view! {
            <DockBody held path />
        };
        match (of, shown) {
            (BodyOf::Bar, Some(shown)) => {
                let docks = Rc::clone(&docks);
                view! {
                    <DockBarRoom docks heard shown body />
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
fn DockBody(held: Rc<Held>, path: DockTabPath) -> NodeId {
    let slot = EmbedSlot::new();
    let tab = use_dock_tab();
    let body = Rc::new(Body {
        id: held.id(&path),
        path,
        slot,
        tab,
        pane: use_dock_pane(),
    });
    let id = body.id;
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
    });
    view! {
        <Embed slot />
    }
}
