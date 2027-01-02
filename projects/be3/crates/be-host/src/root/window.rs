//! What a root's frame shows natively: each surface its layer list names drawn on the window's
//! device (`Surfaces`), the root started on that device (`start`).

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashSet},
    rc::Rc,
    sync::Arc,
};

use be_host_desktop::desktop_host::{DesktopHost, Host, PictureSurface, WindowPicture};
use be_host_root::keeper::{AppShot, Place, Placed, Shot, WindowFrame};
use be_lib_layers::{Layer, LayerList, Surface};
use be_lib_texture_quad::{Pipelines, Quad, Quads};
use be_lib_ui_types::window::{
    WindowId, WindowLevel, WindowPlacement, WindowReport, WindowRequest,
};
use be_lib_window_system::display::Displays;
use be_lib_window_system::window::Readiness;
use be_sdk_api::HostWindowId;
use be_wasm_host::PresentedTexture;
use be_wasm_root_api::SafeArea;
use be_wasm_root_host::Root;
use beui::native::painting::{Painting, Paints, Pixels};
use beui::native::{Draw, DrawAt, Drawing as GpuDrawing, compose, draw_gpu};
use beui::primitives::{Drawing, Frame, Layers, WindowLayer};
use beui::reactive::*;
use beui::window::WindowSpec;
use beui::{
    Extent, InertBelow, InsetSides, LayerLevel, Placement, WindowHandle, opens_windows,
    placed_windows, provide_window,
};

use super::{SHOWN, WindowRoot};

mod glass;

use be_lib_glass::Eye;
#[cfg(test)]
pub(crate) use glass::is_glass;
pub(crate) use glass::{Cut, Glazed, Glazier};
use glass::{Step, changed_glass, through_glass};

/// What the windows show of the root's frames: the surfaces of the last, drawn into the
/// document as one drawing per window, the host's own and each the root opened.
pub(super) struct Surfaces {
    /// What the host's own window shows: the root's layers, then those over them.
    main: Composited,
    /// The two, be-reports' last.
    shown: [Resolved; 2],
    /// How far down the host's own window the root's starts, in points: under the strip
    /// (`super::reports`).
    pub(super) top: f32,
    /// Whether the list of reports covers the window, and with it the windows shown in it.
    covered: Signal<bool>,
    /// The colour under the host's own window's layers.
    background: Signal<Option<[u8; 4]>>,
    /// What the host's own window has to see of the root.
    ready: Signal<Readiness>,
    /// And of be-reports (`Drawn::to_see`), none until it draws where it is to: the window is first
    /// seen with the strip.
    over: Signal<Option<Readiness>>,
    /// The windows the root opened (`frame-done.window-requests`), each a `Window` of the
    /// document, which beui hosts as it hosts windows on the platform: a window of its own
    /// where the platform opens them (displays under DRM, headless tests), else an overlay in
    /// the host's window.
    opened: Signal<Vec<Opened>>,
    /// The displays the platform shows windows on, where it has several.
    displays: Option<Displays>,
    /// What happened to the windows the root opened since its last frame, in its ids.
    reports: Rc<RefCell<Vec<WindowReport>>>,
    /// Where the pointer last was in the host's own window, in its points: where a window the
    /// root opens at the pointer opens.
    pointer: beui::Pos2,
    /// The window a press is held in, by the root's id (the host's own as `WindowId::MAIN`),
    /// which the pointer's input goes to until it is let go, wherever it moves.
    captured: Option<WindowId>,
    /// The window last pressed in, which the keyboard's input goes to.
    focused: WindowId,
    /// The window the pointer was last over.
    hovered: WindowId,
    /// What the root's own surfaces painted when last asked (drive's `paint`), by their ids.
    paintings: Rc<RefCell<BTreeMap<u64, Painting>>>,
    /// What the root draws on, whose driver's cache the windows' own pipeline is made from.
    display: be_wasm_host::Display,
    /// What draws the glass in its windows.
    glazier: Rc<Glazier>,
}

/// A window's layers, bottom first, each with what it shows.
pub(super) type Resolved = Vec<(Layer, Shown)>;

/// Tells a painting of be-reports' surface from one of the root's (`Surfaces::paintings`).
const REPORTS_PAINTED: u32 = u32::MAX;

/// One window's drawing of the root's layers for it.
struct Composited {
    /// What the window shows of the root's last frame.
    shown: Signal<Option<GpuDrawing>>,
    /// What the last frame showed, so an unchanged frame keeps its drawing, which shows it.
    drawn: Rc<RefCell<Vec<(Layer, Shown)>>>,
    /// The drawing showing `drawn`, redrawn where a frame changed it.
    drawing: Option<GpuDrawing>,
    /// What the drawing keeps while there is glass among `drawn`.
    glazed: Rc<RefCell<Glazed>>,
    /// What it was last shown to.
    eye: Eye,
}

/// A window the root opened, while it is open.
#[derive(Clone)]
struct Opened {
    /// The colour under its layers, the host's own window's until the root's first frame of it.
    background: Signal<Option<[u8; 4]>>,
    /// The window by the root's id for it.
    id: WindowId,
    /// The document's window showing it.
    shown: WindowId,
    open: WindowRequest,
    /// Its size, in points: as the root asked it, then as its host reports it.
    size: Signal<beui::Vec2>,
    /// The pixels a point of it is drawn at, once a platform that shows it as a window of its
    /// own said: else the host's own window's.
    pixels_per_point: Rc<Cell<Option<f32>>>,
    /// Where its top left is in the host's own window, in its points, while it shows there as an
    /// overlay (a platform that opens no windows of its own: winit, headless).
    at: Signal<beui::Pos2>,
    composited: Rc<RefCell<Composited>>,
    /// What moves, resizes and places it, once it is built.
    handle: Rc<Cell<Option<WindowHandle>>>,
    /// What its document's window reported since the root's last frame, in the root's id.
    reports: Rc<RefCell<Vec<WindowReport>>>,
}

impl Surfaces {
    /// How many bytes the pictures its glass is drawn into take.
    #[cfg(target_os = "linux")]
    pub(super) fn glass_bytes(&self) -> u64 {
        self.glazier.bytes()
    }

    /// The document the window shows, which draws what the root drew, with the surfaces it
    /// shows them by. Under `--desktop` the platform's desktop host is made while the document
    /// is.
    pub(super) fn document(
        desktop: bool,
        background: Option<[u8; 4]>,
    ) -> (beui::native::Document, Self) {
        let mut shown = None;
        let document = beui_host::native::build(|| {
            // Under `--desktop` the platform's desktop host runs here (the Wayland compositor on
            // Linux), so programs run and their windows reach the desktop app.
            if desktop {
                Host::create();
                // Its windows reach the desktop app the root shows, and the root.
                be_host_desktop::desktop_host::publish_windows();
                super::platform::publish_windows();
            }
            let drawing = create_signal(None::<GpuDrawing>);
            let windows = create_signal(Vec::<Opened>::new());
            let background = create_signal(background);
            let ready = create_signal(Readiness::Nothing);
            let covered = create_signal(false);
            let over = create_signal(Some(Readiness::Nothing));
            shown = Some((drawing, windows, background, (ready, over), covered));
            let ready = create_memo(move || match over.get() {
                Some(Readiness::Nothing) => ready.get(),
                Some(seen) => seen,
                None => Readiness::Nothing,
            });
            view! {
                <WindowRoot title="be-host" background ready>
                    <Layers>
                        <Frame takes_insets={InsetSides::ALL}>
                            <Drawing @test_id={SHOWN} draw={move || draw_gpu(drawing.get())} />
                        </Frame>
                        <ForEach
                            value={windows}
                            key={|opened: &Opened| opened.id}
                        >|opened: ReadSignal<Opened>|
                            <OpenedWindow opened={opened.get_untracked()} covered />
                        </ForEach>
                    </Layers>
                </WindowRoot>
            }
        });
        let (shown, opened, background, (ready, over), covered) =
            shown.expect("the drawing's signals are made while the document is built");
        let surfaces = Self {
            main: Composited::new(shown),
            shown: Default::default(),
            top: 0.0,
            covered,
            background,
            ready,
            over,
            opened,
            displays: None,
            pointer: beui::Pos2::ZERO,
            captured: None,
            focused: WindowId::MAIN,
            hovered: WindowId::MAIN,
            reports: Rc::default(),
            paintings: Rc::default(),
            display: Default::default(),
            glazier: Rc::default(),
        };
        (document, surfaces)
    }

    /// Gives each window the background the root asks of it.
    pub(super) fn set_backgrounds(
        &self,
        asked: &[be_wasm_root_api::AskedOfWindow],
        document: &mut beui::native::Document,
    ) {
        for asked in asked {
            let shown = match asked.window {
                None => Some(self.background),
                Some(id) => self.opened.with_untracked(|opened| {
                    let opened = opened.iter().find(|opened| opened.id.raw() == id);
                    opened.map(|opened| opened.background)
                }),
            };
            if let Some(shown) = shown {
                super::set_background(shown, asked, document);
            }
        }
    }

    /// Tells the host's own window what the root's frame has to see.
    pub(super) fn set_shows(
        &self,
        shows: be_wasm_root_api::Shows,
        document: &mut beui::native::Document,
    ) {
        super::set_shows(self.ready, super::readiness(shows), document);
    }

    /// Tells it what be-reports' last picture has to see, or that it is to draw its first.
    pub(super) fn set_over(
        &self,
        shows: Option<be_wasm_root_api::Shows>,
        document: &mut beui::native::Document,
    ) {
        super::set_shows(self.over, shows.map(super::readiness), document);
    }

    /// Does what the root asked of its windows (`frame-done.window-requests`). A window it asks
    /// open by the host's own id, or by one open already, is closed again at once, and so
    /// reported.
    pub(super) fn request(
        &mut self,
        requests: Vec<WindowRequest>,
        document: &mut beui::native::Document,
    ) {
        for request in requests {
            let window = request.window();
            let opened = self
                .opened
                .with_untracked(|opened| opened.iter().find(|opened| opened.id == window).cloned());
            match (request, opened) {
                (WindowRequest::Open { .. }, Some(_)) => {
                    self.reports.borrow_mut().push(WindowReport::Closed(window));
                }
                (WindowRequest::Open { .. }, None) if window.is_main() => {
                    self.reports.borrow_mut().push(WindowReport::Closed(window));
                }
                (open @ WindowRequest::Open { size, .. }, None) => {
                    let windows = self.opened;
                    let at = self.opens_at(&open);
                    let background = self.background;
                    beui::native::enter(document, || {
                        let opened = Opened {
                            background: create_signal(background.get_untracked()),
                            id: window,
                            shown: WindowId::next(),
                            open,
                            size: create_signal(size),
                            pixels_per_point: Rc::default(),
                            at: create_signal(at),
                            composited: Rc::new(RefCell::new(Composited::new(create_signal(None)))),
                            handle: Rc::default(),
                            reports: Rc::default(),
                        };
                        windows.update(|windows| windows.push(opened));
                    });
                }
                (WindowRequest::Close(_), Some(_)) => {
                    let windows = self.opened;
                    beui::native::enter(document, || {
                        windows.update(|windows| windows.retain(|opened| opened.id != window));
                    });
                    self.reports.borrow_mut().push(WindowReport::Closed(window));
                }
                (WindowRequest::Resize { size, .. }, Some(opened)) => {
                    beui::native::enter(document, || opened.size.set(size));
                }
                (WindowRequest::BeginMove(_), Some(opened)) => {
                    if let Some(handle) = opened.handle.get() {
                        handle.begin_move();
                    }
                }
                (WindowRequest::BeginResize { edge, .. }, Some(opened)) => {
                    if let Some(handle) = opened.handle.get() {
                        handle.begin_resize(edge);
                    }
                }
                (WindowRequest::Place { placement, .. }, Some(opened)) => {
                    if let Some(handle) = opened.handle.get() {
                        handle.place(placement);
                    }
                }
                // Raising one, and anything asked of a window that is not open, does nothing yet.
                (WindowRequest::Raise(_), _) | (_, None) => {}
            }
        }
    }

    /// Where a window `open` opens, as an overlay in the host's own window: at the pointer, or
    /// over the host's window or one the root opened where it says, else at the top left.
    fn opens_at(&self, open: &WindowRequest) -> beui::Pos2 {
        let WindowRequest::Open { placement, .. } = open else {
            return beui::Pos2::ZERO;
        };
        match placement {
            WindowPlacement::AtPointer => self.pointer,
            WindowPlacement::Over { window, at } if window.is_main() => {
                *at + beui::vec2(0.0, self.top)
            }
            WindowPlacement::Over { window, at } => self
                .opened
                .with_untracked(|opened| {
                    opened
                        .iter()
                        .find(|opened| opened.id == *window)
                        .map(|opened| opened.at.get_untracked())
                })
                .map_or(*at, |origin| origin + at.to_vec2()),
            WindowPlacement::Host(_) => beui::Pos2::ZERO,
        }
    }

    /// Which of the root's windows `input` in the document's `window` is for, by the root's id
    /// for it (the host's own as `WindowId::MAIN`), and the input in that window's pixels at
    /// `scale`. A window of its own the platform opened for one names it. Over the host's own
    /// window, where the root's windows show as overlays, the pointer's input goes to the
    /// topmost one under it, or to the one a press is held in until it is let go, moved into
    /// its pixels; the keyboard's to the one last pressed in.
    pub(super) fn retarget(
        &mut self,
        window: WindowId,
        input: beui::Input,
        scale: f32,
    ) -> (WindowId, beui::Input) {
        if !window.is_main() {
            let root = self.opened.with_untracked(|opened| {
                opened
                    .iter()
                    .find(|opened| opened.shown == window)
                    .map(|opened| opened.id)
            });
            let target = root.unwrap_or(window);
            self.note(target, &input);
            if position(&input).is_some() {
                self.hovered = target;
            }
            return (target, input);
        }
        let Some(at) = position(&input) else {
            return match &input {
                beui::Input::Key(_)
                | beui::Input::Text(_)
                | beui::Input::Ime(_)
                | beui::Input::Paste(_)
                | beui::Input::PastePiece(_) => (self.focused(), input),
                _ => (WindowId::MAIN, input),
            };
        };
        let points = beui::pos2(at.x / scale, at.y / scale);
        self.pointer = points;
        let captured = self.captured.map(|window| self.open_or_main(window));
        let over = captured.unwrap_or_else(|| {
            self.opened.with_untracked(|opened| {
                opened
                    .iter()
                    .rev()
                    .filter(|opened| {
                        !opened
                            .handle
                            .get()
                            .is_some_and(|handle| handle.hosted().get_untracked())
                    })
                    .find(|opened| {
                        beui::Rect::from_min_size(
                            opened.at.get_untracked(),
                            opened.size.get_untracked(),
                        )
                        .contains(points)
                    })
                    .map_or(WindowId::MAIN, |opened| opened.id)
            })
        });
        self.note(over, &input);
        self.hovered = over;
        let origin = self.opened.with_untracked(|opened| {
            opened
                .iter()
                .find(|opened| opened.id == over)
                .map(|opened| opened.at.get_untracked())
        });
        let origin = origin.map_or(beui::vec2(0.0, self.top), beui::Pos2::to_vec2);
        (over, input.translated(-(origin * scale)))
    }

    /// The root's window files dragged over the document's `window` are over, by its id for it:
    /// over the host's own, the one shown there under the pointer.
    pub(super) fn dragged_over(&self, window: WindowId) -> WindowId {
        match window.is_main() {
            true => match self.overlay(self.hovered) {
                Some(_) => self.hovered,
                None => window,
            },
            false => self.opened.with_untracked(|opened| {
                let mut opened = opened.iter();
                let over = opened.find(|opened| opened.shown == window);
                over.map_or(WindowId::MAIN, |opened| opened.id)
            }),
        }
    }

    /// The window the pointer was last over, by the root's id for it (the host's own as
    /// `WindowId::MAIN`), while it is open.
    pub(super) fn hovered(&self) -> WindowId {
        self.open_or_main(self.hovered)
    }

    /// The window last pressed in, which holds the keyboard, while it is open.
    pub(super) fn focused(&self) -> WindowId {
        self.open_or_main(self.focused)
    }

    fn open_or_main(&self, window: WindowId) -> WindowId {
        match self
            .opened
            .with_untracked(|opened| opened.iter().any(|opened| opened.id == window))
        {
            true => window,
            false => WindowId::MAIN,
        }
    }

    /// Where the root's window `window` shows in the host's own window, in its points, while it
    /// is open there as an overlay; for the host's own, all of it is at its top left.
    pub(super) fn overlay(&self, window: WindowId) -> Option<beui::Rect> {
        self.opened.with_untracked(|opened| {
            let opened = opened.iter().find(|opened| opened.id == window)?;
            let hosted = opened
                .handle
                .get()
                .is_some_and(|handle| handle.hosted().get_untracked());
            (!hosted).then(|| {
                beui::Rect::from_min_size(opened.at.get_untracked(), opened.size.get_untracked())
            })
        })
    }

    /// Where the root's window `window` shows, in the points of the document's window showing
    /// it: the host's own, where it is an overlay there, or all of a window of its own.
    pub(super) fn shown(&self, window: WindowId) -> Option<beui::Rect> {
        self.overlay(window).or_else(|| {
            self.opened.with_untracked(|opened| {
                let opened = opened.iter().find(|opened| opened.id == window)?;
                Some(beui::Rect::from_min_size(
                    beui::Pos2::ZERO,
                    opened.size.get_untracked(),
                ))
            })
        })
    }

    /// The document's windows showing the root's windows of their own (a platform that opens
    /// them), by the root's id for each.
    pub(super) fn hosted(&self) -> Vec<(WindowId, WindowId)> {
        self.opened.with_untracked(|opened| {
            opened
                .iter()
                .filter(|opened| {
                    opened
                        .handle
                        .get()
                        .is_some_and(|handle| handle.hosted().get_untracked())
                })
                .map(|opened| (opened.id, opened.shown))
                .collect()
        })
    }

    /// The document's window that shows only the root's window `window` (the host's own as none),
    /// which `frame-request.windows` names by the root's id: none for an overlay, which shows in
    /// the host's own with what else does.
    pub(super) fn alone_in(&self, window: Option<u64>) -> Option<WindowId> {
        let Some(root) = window.map(WindowId::from_raw) else {
            return Some(WindowId::MAIN);
        };
        let mut hosted = self.hosted().into_iter();
        hosted
            .find(|(window, _)| *window == root)
            .map(|(_, shown)| shown)
    }

    /// The document's window showing the root's window `window`: one of its own, or the host's
    /// own, which overlays show in too.
    pub(super) fn showing(&self, window: WindowId) -> WindowId {
        let hosted = self.hosted().into_iter();
        hosted
            .filter(|(root, _)| *root == window)
            .map(|(_, shown)| shown)
            .next()
            .unwrap_or(WindowId::MAIN)
    }

    /// The root's windows open in the document, by its ids.
    pub(super) fn open_windows(&self) -> Vec<WindowId> {
        self.opened
            .with_untracked(|opened| opened.iter().map(|opened| opened.id).collect())
    }

    /// Notes a press in `window`, which gives that window the keyboard's input, as the platform
    /// giving it the keyboard does. One in the host's own window or an overlay there holds the
    /// pointer's until it is let go; of windows of their own, the platform says which a held
    /// press is over.
    fn note(&mut self, window: WindowId, input: &beui::Input) {
        match input {
            beui::Input::PointerButton { pressed: true, .. }
            | beui::Input::Touch {
                phase: beui::TouchPhase::Start,
                ..
            } => {
                let here = window.is_main() || self.overlay(window).is_some();
                self.captured = here.then_some(window);
                self.focused = window;
            }
            beui::Input::Focus(true) => self.focused = window,
            beui::Input::PointerButton { pressed: false, .. }
            | beui::Input::Touch {
                phase: beui::TouchPhase::End | beui::TouchPhase::Cancel,
                ..
            }
            | beui::Input::PointersCancelled => self.captured = None,
            _ => {}
        }
    }

    /// What happened to the windows the root opened since the last call, in its ids: those it
    /// closed, those the host would not open, and what the document's windows reported.
    pub(super) fn take_reports(
        &mut self,
        document: &mut beui::native::Document,
    ) -> Vec<WindowReport> {
        let mut reports = std::mem::take(&mut *self.reports.borrow_mut());
        for opened in self.opened.get_untracked() {
            reports.extend(opened.take_reports());
        }
        let closed: Vec<WindowId> = reports
            .iter()
            .filter_map(|report| match report {
                WindowReport::Closed(window) => Some(*window),
                _ => None,
            })
            .collect();
        if !closed.is_empty() {
            let windows = self.opened;
            beui::native::enter(document, || {
                windows.update(|opened| opened.retain(|opened| !closed.contains(&opened.id)));
            });
        }
        reports
    }

    /// The displays the root's windows may open on (`frame-request.displays`), the one the host's
    /// own window is on first, as the platform lists them.
    pub(super) fn displays(&self) -> Vec<be_wasm_root_api::Display> {
        let Some(displays) = &self.displays else {
            return Vec::new();
        };
        displays
            .displays()
            .into_iter()
            .map(|display| be_wasm_root_api::Display {
                placement: Displays::placement_of(&display.id).0,
                id: display.id,
                x: display.position.x,
                y: display.position.y,
                size: be_wasm_root_api::WindowSize {
                    width: display.size.x,
                    height: display.size.y,
                    pixels_per_point: display.scale,
                },
            })
            .enumerate()
            .map(|(index, mut display)| {
                if index == 0 {
                    display.y += self.top;
                    display.size.height -= self.top;
                }
                display
            })
            .collect()
    }

    /// Where the points of the root's window `window` start on the desktop: where its display
    /// does, the host's own on the first. None for one on no display.
    fn origin(&self, window: Option<WindowId>) -> Option<beui::Vec2> {
        let displays = self.displays.as_ref()?;
        let Some(window) = window else {
            let first = displays.displays().into_iter().next()?;
            return Some(first.position.to_vec2());
        };
        self.opened.with_untracked(|opened| {
            let opened = opened.iter().find(|opened| opened.id == window)?;
            let WindowRequest::Open {
                placement: WindowPlacement::Host(placement),
                ..
            } = &opened.open
            else {
                return None;
            };
            let display = displays.display(&displays.placed(placement)?)?;
            Some(display.position.to_vec2())
        })
    }

    /// The windows the root's next frame is drawn in: the host's own at `main`, then each it
    /// opened at its size, at `main`'s pixels a point but for those the platform shows at their own.
    pub(super) fn windows(
        &self,
        main: be_wasm_root_api::ShownWindow,
    ) -> Vec<be_wasm_root_api::ShownWindow> {
        let pixels_per_point = main.size.pixels_per_point;
        let mut windows = vec![main];
        windows.extend(self.opened.get_untracked().into_iter().map(|opened| {
            let shown = opened.size.get_untracked();
            be_wasm_root_api::ShownWindow {
                window: Some(opened.id.raw()),
                size: be_wasm_root_api::WindowSize {
                    width: shown.x,
                    height: shown.y,
                    pixels_per_point: opened.pixels_per_point.get().unwrap_or(pixels_per_point),
                },
                safe_area: SafeArea::default(),
            }
        }));
        windows
    }

    /// Shows the root's windows on the platform's displays, drawn on the root's `display`.
    pub(super) fn connect(
        &mut self,
        setup: &be_lib_window_system::app::Setup,
        display: &be_wasm_host::Display,
    ) {
        self.display = display.clone();
        self.displays = setup.get::<Displays>().cloned();
        self.glazier.wakes(setup.waker.clone());
    }

    /// The popups of the program windows the last frame showed (`host_popups`).
    pub(super) fn host_popups(&self) -> Vec<be_wasm_root_api::HostPopup> {
        let opened = self.opened.get_untracked();
        let opened: Vec<_> = opened
            .iter()
            .map(|opened| Rc::clone(&opened.composited.borrow().drawn))
            .collect();
        host_popups(std::iter::once(&self.main.drawn).chain(&opened))
    }

    /// Keeps what the root's surfaces painted, as drive asked (`take_paintings`), for the
    /// window's paintings.
    pub(super) fn painted(&mut self, app: &str, painted: Vec<u8>) {
        let mut paintings = self.paintings.borrow_mut();
        paintings.retain(|surface, _| *surface == u64::from(REPORTS_PAINTED));
        paintings.extend(beui_root_painting::decode(app, &painted));
    }

    /// Keeps what be-reports' one surface painted.
    pub(super) fn painted_reports(&mut self, painted: BTreeMap<u64, Painting>) {
        let painted = painted.into_values().next();
        self.paintings
            .borrow_mut()
            .extend(painted.map(|painted| (u64::from(REPORTS_PAINTED), painted)));
    }

    /// Shows `layers` over the root's in the host's own window: those of be-reports, or none.
    pub(super) fn show_reports(
        &mut self,
        layers: Option<Resolved>,
        document: &mut beui::native::Document,
    ) {
        let mut layers = layers.unwrap_or_default();
        for (layer, _) in &mut layers {
            layer.surface = Surface::Root(REPORTS_PAINTED);
        }
        self.shown[1] = layers;
        self.show_main(document);
    }

    /// Hides the windows shown in the host's own while the list of reports covers it.
    pub(super) fn cover(&self, covered: bool, document: &mut beui::native::Document) {
        let shown = self.covered;
        beui::native::enter(document, || shown.set(covered));
    }

    /// Moves what `list` shows in the host's own window under the strip.
    pub(super) fn move_under(&self, list: &mut LayerList) {
        let mut windows = list.windows.iter_mut();
        if let Some(main) = windows.find(|window| window.window.is_none()) {
            for layer in &mut main.layers {
                layer.transform.y += self.top;
            }
        }
    }

    fn show_main(&mut self, document: &mut beui::native::Document) {
        self.main.show(
            self.shown.concat(),
            (&self.paintings, &self.display, &self.glazier),
            Eye {
                size: document.viewport_rect().size(),
                pixels_per_point: document.pixels_per_point(),
            },
            document,
        );
    }

    /// Shows the layers of `list` in its windows: each texture the root or an app it embeds
    /// drew, and under `--desktop` each program window it placed in the host's own window or on a
    /// display, which this places on the desktop. A window it names that is not open shows nothing.
    pub(super) fn show(
        &mut self,
        desktop: bool,
        texture: impl Fn(Surface) -> Option<Shown>,
        list: LayerList,
        document: &mut beui::native::Document,
    ) {
        let mut shown = resolve(desktop, texture, list, |window| match window {
            None => Some(self.origin(None).unwrap_or_default()),
            opened => self.origin(opened),
        });
        let own = document.pixels_per_point();
        self.shown[0] = shown.remove(&WindowId::MAIN).unwrap_or_default();
        self.show_main(document);
        let drawing = (&self.paintings, &self.display, &self.glazier);
        for opened in self.opened.get_untracked() {
            let layers = shown.remove(&opened.id).unwrap_or_default();
            opened.composited.borrow_mut().show(
                layers,
                drawing,
                Eye {
                    size: opened.size.get_untracked(),
                    pixels_per_point: opened.pixels_per_point.get().unwrap_or(own),
                },
                document,
            );
        }
    }

    /// What each window of `root` shows now, but for be-reports over it.
    pub(super) fn framed(&self, root: &Root) -> Vec<WindowFrame> {
        let main = window_frame(None, root, &self.main, self.background, self.top);
        let opened = self.opened.get_untracked().into_iter().map(|opened| {
            let shown = opened.composited.borrow();
            window_frame(Some(opened.id), root, &shown, opened.background, 0.0)
        });
        std::iter::once(main).chain(opened).collect()
    }

    /// The surfaces of apps the host's own window shows, each with a copy the gpu makes of its
    /// texture now.
    pub(super) fn apps(&self) -> Vec<AppShot> {
        let Some((device, queue)) = self.display.device() else {
            return Vec::new();
        };
        let to_pixels = be_lib_layers::Affine::scaling(self.main.eye.pixels_per_point);
        let mut apps: Vec<AppShot> = Vec::new();
        for (layer, shown) in self.main.drawn.borrow().iter() {
            let (
                Surface::Screen { instance, surface } | Surface::Anchored { instance, surface },
                Shown::Texture(shown),
            ) = (layer.surface, shown)
            else {
                continue;
            };
            let (matrix, clip) = (layer.transform.then(&to_pixels), layer.clip);
            let place = Place {
                matrix: [
                    matrix.xx, matrix.xy, matrix.yx, matrix.yy, matrix.x, matrix.y,
                ],
                clip: [clip.min.x, clip.min.y, clip.max.x, clip.max.y],
            };
            let mut same = apps.iter_mut();
            let same = same.find(|app| (app.instance, app.surface) == (instance, surface));
            if let Some(app) = same {
                app.places.push(place);
                continue;
            }
            let alpha = be_lib_texture_readback::Alpha::Kept;
            let Some(copying) =
                be_lib_texture_readback::copy(&device, &queue, &shown.texture, shown.size, alpha)
            else {
                continue;
            };
            let read = move || {
                let read = copying.read()?;
                Some(Shot {
                    width: read.width,
                    height: read.height,
                    pixels: read.rgba,
                })
            };
            apps.push(AppShot {
                instance,
                surface,
                places: vec![place],
                read: Box::new(read),
            });
        }
        apps
    }

    /// Has the windows with glass drawn with it once what draws it is made, which until then show
    /// plain fills in its place.
    pub(super) fn glaze(&mut self, document: &mut beui::native::Document) {
        if self.glazier.newly_ready() {
            self.main.glaze(document);
            for opened in self.opened.get_untracked() {
                opened.composited.borrow_mut().glaze(document);
            }
        }
    }

    /// Whether what draws the windows' glass is being made (`Glazier::making`).
    pub(super) fn making_glass(&self) -> bool {
        self.glazier.making()
    }

    /// Waits until what draws glass on `device` is made.
    #[cfg(test)]
    pub(super) fn glass_made(&self, device: &wgpu::Device) {
        while self.glazier.glass(device, &self.display).is_none() {
            std::thread::yield_now();
        }
    }

    /// What the host's own window has drawn (`Glazed::drew`).
    #[cfg(test)]
    pub(super) fn drew(&self) -> (u64, u64) {
        self.main.glazed.borrow().drew
    }

    /// Lets go of what is kept to draw the windows again quickly, since no one sees them.
    pub(super) fn hide(&self) {
        self.main.glazed.take();
        for opened in self.opened.get_untracked() {
            opened.composited.borrow().glazed.take();
        }
    }
}

/// What `composited` shows of `root`'s `window`, which starts `top` points down in it.
fn window_frame(
    window: Option<WindowId>,
    root: &Root,
    composited: &Composited,
    background: Signal<Option<[u8; 4]>>,
    top: f32,
) -> WindowFrame {
    let drawn = composited.drawn.borrow();
    let layers = drawn
        .iter()
        .filter(|(layer, _)| layer.surface != Surface::Root(REPORTS_PAINTED));
    let placed = layers.map(|(layer, shown)| {
        let behind = match layer.surface {
            Surface::Screen { instance, surface } | Surface::Anchored { instance, surface } => {
                root.is_behind(instance, surface)
            }
            Surface::Root(_) | Surface::Host(_) | Surface::Fill => false,
        };
        Placed {
            id: layer.id,
            surface: layer.surface,
            present: match shown {
                // Without the epoch of the gpu it was made on.
                Shown::Texture(texture) => Some(texture.serial & u64::from(u32::MAX)),
                Shown::Window(_) | Shown::Painted | Shown::Fill | Shown::Glass(_) => None,
            },
            size: layer.size,
            transform: be_lib_layers::Affine {
                y: layer.transform.y - top,
                ..layer.transform
            },
            clip: layer.clip,
            corner_radii: layer.corner_radii,
            opacity: layer.opacity,
            fill: layer.fill,
            effect: layer.effect.clone(),
            held: layer.held || behind,
        }
    });
    let Eye {
        size,
        pixels_per_point,
    } = composited.eye;
    WindowFrame {
        window: window.map(WindowId::raw),
        size: [size.x, size.y - top],
        pixels_per_point,
        background: background.get_untracked().unwrap_or_default(),
        layers: placed.collect(),
    }
}

/// Each popup surface's rect, in its window's logical pixels, by the window's surface, of the
/// program windows shown in `drawn`.
pub(super) fn host_popups<'a>(
    drawn: impl Iterator<Item = &'a Rc<RefCell<Vec<(Layer, Shown)>>>>,
) -> Vec<be_wasm_root_api::HostPopup> {
    let mut popups: Vec<be_wasm_root_api::HostPopup> = Vec::new();
    let mut seen = Vec::new();
    for drawn in drawn {
        for (layer, shown) in drawn.borrow().iter() {
            let (Surface::Host(surface), Shown::Window(picture)) = (layer.surface, shown) else {
                continue;
            };
            // Its popups' layers, and those in the windows of other displays it is on, show the
            // same picture: its popups count once.
            if seen.contains(&surface) {
                continue;
            }
            seen.push(surface);
            popups.extend(
                picture
                    .surfaces
                    .iter()
                    .filter(|shown| shown.popup)
                    .map(|shown| be_wasm_root_api::HostPopup {
                        surface,
                        x: shown.rect.min.x,
                        y: shown.rect.min.y,
                        width: shown.rect.width(),
                        height: shown.rect.height(),
                    }),
            );
        }
    }
    popups
}

/// The bytes of the pictures that `named` has be-host keep of the apps' surfaces, shown or not.
#[cfg(target_os = "linux")]
pub(super) fn pictures(named: &be_lib_layers::WindowLayers) -> u64 {
    let surfaces: std::collections::HashMap<Surface, u64> = named
        .layers
        .iter()
        .filter(|layer| {
            matches!(
                layer.surface,
                Surface::Screen { .. } | Surface::Anchored { .. }
            )
        })
        .map(|layer| {
            let (width, height) = layer.size;
            (layer.surface, u64::from(width) * u64::from(height) * 4)
        })
        .collect();
    surfaces.values().sum()
}

/// What each surface `list` names of `root` and the apps it embeds shows, which it keeps.
pub(super) fn textures<'a>(
    root: &'a mut Root,
    list: &LayerList,
) -> impl Fn(Surface) -> Option<Shown> + use<'a> {
    // What a surface of an app the root embeds showed stays while the list names it, shown
    // or not: the last frame the root keeps of a view hidden while its app draws it anew
    // (be-sdk-root's `Embedded::kept_layers`), as be-host keeps its own views'.
    let named: HashSet<(u64, u32)> = list
        .windows
        .iter()
        .flat_map(|window| &window.layers)
        .filter_map(|layer| match layer.surface {
            Surface::Screen { instance, surface } | Surface::Anchored { instance, surface } => {
                Some((instance, surface))
            }
            Surface::Root(_) | Surface::Host(_) | Surface::Fill => None,
        })
        .collect();
    root.retain(|instance, surface| named.contains(&(instance, surface)));
    let root = &*root;
    move |surface| match surface {
        Surface::Screen { instance, surface } | Surface::Anchored { instance, surface } => {
            texture(root.surface(instance, surface), root.draws())
        }
        Surface::Root(surface) => texture(root.own_surface(surface), root.draws()),
        Surface::Host(_) | Surface::Fill => None,
    }
}

/// What a surface presented as `texture` shows: its painting alone under a host that does not
/// draw (`draws`), where a surface holds no texture.
pub(super) fn texture(texture: Option<&PresentedTexture>, draws: bool) -> Option<Shown> {
    match texture {
        Some(texture) => Some(Shown::Texture(texture.clone())),
        None => (!draws).then_some(Shown::Painted),
    }
}

/// The shown layers of `list` by their window, each with what it shows, as `texture` says of a
/// surface a root or an app drew. Under `--desktop` this
/// places each program window it shows on the desktop, where its window's points start at
/// `origin`: one in a window with none shows nothing.
pub(super) fn resolve(
    desktop: bool,
    texture: impl Fn(Surface) -> Option<Shown>,
    list: LayerList,
    origin: impl Fn(Option<WindowId>) -> Option<beui::Vec2>,
) -> BTreeMap<WindowId, Vec<(Layer, Shown)>> {
    let mut placed: Vec<(HostWindowId, beui::Vec2, be_lib_layers::Affine)> = Vec::new();
    let mut windows = BTreeMap::new();
    for window in list.windows {
        let at = origin(window.window);
        let layers = window
            .layers
            .into_iter()
            .filter(|layer| layer.shown)
            .filter_map(|layer| {
                let shown = shown_of(
                    &layer,
                    &texture,
                    at.filter(|_| desktop).map(|at| (&mut placed, at)),
                )?;
                Some((layer, shown))
            })
            .collect();
        windows.insert(window.window.unwrap_or(WindowId::MAIN), layers);
    }
    if desktop {
        Host::place_windows(&placed);
    }
    windows
}

/// What `layer` shows: what `texture` says of its surface, a program window the root placed where
/// `placed` takes them (under `--desktop`, a window whose points start there on the desktop), or
/// its fill. None for a layer that shows nothing.
fn shown_of(
    layer: &Layer,
    texture: impl Fn(Surface) -> Option<Shown>,
    placed: Option<(
        &mut Vec<(HostWindowId, beui::Vec2, be_lib_layers::Affine)>,
        beui::Vec2,
    )>,
) -> Option<Shown> {
    let shown = match layer.surface {
        // A program window the root placed, which the desktop host configures to its layer's
        // size (its pixels are the window's logical pixels) and draws once it drew something
        // (`DesktopHost::picture`). It is placed as its layer shows it, zoomed or turned too, so
        // its popups are kept on the screen as it shows there; it hears its pointer in its own
        // pixels (the root's router maps it). Its popups' layer (what it draws past its place)
        // shows the same picture.
        Surface::Host(window) => {
            let (placed, at) = placed?;
            let window = HostWindowId(window);
            // One across two displays shows in the windows of both, at one place on the desktop.
            if !placed.iter().any(|(held, ..)| *held == window) {
                let size = beui::vec2(layer.size.0 as f32, layer.size.1 as f32);
                let transform = be_lib_layers::Affine {
                    x: layer.transform.x + at.x,
                    y: layer.transform.y + at.y,
                    ..layer.transform
                };
                placed.push((window, size, transform));
            }
            Host::picture(window).map(Shown::Window)
        }
        // Glass is the only effect it draws.
        Surface::Fill if glass::is_glass(layer) => Some(Shown::Glass(Cut::default())),
        surface => texture(surface),
    };
    // A layer whose surface shows nothing yet (a child its app has not drawn) still shows its
    // fill, as one of an effect that is not drawn does its panes'.
    let filled = layer.fill.is_some() || layer.effect.is_some();
    shown.or_else(|| filled.then_some(Shown::Fill))
}

impl Composited {
    fn new(shown: Signal<Option<GpuDrawing>>) -> Self {
        Self {
            shown,
            drawn: Rc::default(),
            drawing: None,
            glazed: Rc::default(),
            eye: Eye {
                size: beui::Vec2::ZERO,
                pixels_per_point: 1.0,
            },
        }
    }

    /// Shows `layers` in its window, which `eye` sees, redrawing only where they changed what
    /// it shows.
    fn show(
        &mut self,
        mut layers: Vec<(Layer, Shown)>,
        (paintings, display, glazier): (
            &Rc<RefCell<BTreeMap<u64, Painting>>>,
            &be_wasm_host::Display,
            &Rc<Glazier>,
        ),
        eye: Eye,
        document: &mut beui::native::Document,
    ) {
        // Where the frame changed what the window shows: each layer whose place or texture
        // changed, where it was and where it is, and of a texture presented again in its place
        // what that present changed. Layers in the order they were in are redrawn there alone,
        // so an app's frame recomposites what it drew of its own layer and not the whole window.
        keep_glass(&self.drawn.borrow(), &mut layers, eye);
        let changed = changed_area(&self.drawn.borrow(), &layers, eye);
        // A frame drawn at the window's new size before this has laid them as the eye saw them before.
        let kept = match self.eye == eye {
            true => slabs_kept(&self.drawn.borrow(), &layers),
            false => None,
        };
        match (&changed, kept) {
            (Some(changed), Some(all)) => self.glazed.borrow_mut().changed(changed, all),
            _ => self.glazed.borrow_mut().moved(),
        }
        let damage = changed.map(|changed| changed.shown);
        self.eye = eye;
        // Kept even when nothing shows anew: a present that changed nothing is still the one the
        // next present's changes follow, which would otherwise redraw its layer whole.
        *self.drawn.borrow_mut() = layers;
        if self.drawn.borrow().is_empty() {
            self.glazed.take();
        }
        if damage.as_ref().is_some_and(beui::native::Region::is_empty) {
            return;
        }
        let drawing = match (damage, &self.drawing) {
            (Some(damage), Some(drawing)) => Some(drawing.redrawn(damage)),
            _ => (!self.drawn.borrow().is_empty()).then(|| {
                beui::native::painted_drawing(ShownLayers::new(
                    Rc::clone(&self.drawn),
                    Rc::clone(paintings),
                    display.clone(),
                    Rc::clone(glazier),
                    Rc::clone(&self.glazed),
                ))
            }),
        };
        self.draw(drawing, document);
    }

    /// Draws the glass it shows anew.
    fn glaze(&mut self, document: &mut beui::native::Document) {
        let mut damage = beui::native::Region::NOTHING;
        for (layer, glass) in glass(&self.drawn.borrow()) {
            damage = damage.union(around(glass.bounds(layer, self.eye)));
        }
        if let Some(drawing) = self.drawing.as_ref().filter(|_| !damage.is_empty()) {
            self.draw(Some(drawing.redrawn(damage)), document);
        }
    }

    fn draw(&mut self, drawing: Option<GpuDrawing>, document: &mut beui::native::Document) {
        self.drawing = drawing.clone();
        let shown = self.shown;
        beui::native::enter(document, || shown.set(drawing));
    }
}

/// One open window is one row of the document's windows, whatever its size.
impl PartialEq for Opened {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.shown == other.shown
    }
}

impl Opened {
    fn take_reports(&self) -> Vec<WindowReport> {
        std::mem::take(&mut *self.reports.borrow_mut())
    }
}

/// The document's window showing `opened`: where the root asked it, at its size, drawing its
/// layers, and telling the root what happened to it in the root's id for it.
#[component]
fn OpenedWindow(opened: Opened, covered: Signal<bool>) -> NodeId {
    let WindowRequest::Open {
        placement,
        role,
        level,
        ..
    } = opened.open.clone()
    else {
        unreachable!("a window is opened by its open request");
    };
    let drawing = opened.composited.borrow().shown;
    let background = opened.background;
    let size = opened.size;
    let at = opened.at;
    let reports = Rc::clone(&opened.reports);
    let handle = Rc::clone(&opened.handle);
    let id = opened.id;
    let scale = Rc::clone(&opened.pixels_per_point);
    let on_report = Callback::new(move |report: WindowReport| {
        match &report {
            WindowReport::Resized { size: shown, .. } => size.set(*shown),
            WindowReport::Scaled {
                pixels_per_point, ..
            }
            | WindowReport::Rastered {
                pixels_per_point, ..
            } => scale.set(Some(*pixels_per_point)),
            _ => {}
        }
        reports.borrow_mut().push(in_root(report, id));
    });
    let shown = opened.shown;
    let (opens, places) = (opens_windows(), placed_windows());
    let on_display = matches!(placement, WindowPlacement::Host(_));
    let hosted = create_memo(move || opens.get() || (on_display && places.get()));
    let real = create_memo(move || Some(if hosted.get() { shown } else { WindowId::MAIN }));
    // It only draws what the root laid out, so nothing in it asks what it is laid out at.
    let pixels_per_point = create_memo(|| None);
    let sized = create_memo(move || size.get());
    let window = WindowHandle::new(shown, sized, pixels_per_point, hosted, real);
    handle.set(Some(window));
    let content = move || {
        provide_window(window);
        let root = view! {
            <WindowRoot background>
                <Drawing draw={move || draw_gpu(drawing.get())} />
            </WindowRoot>
        };
        root.child()
    };
    // Where nothing opens windows it is a layer of the host's own window.
    let layer = match level {
        WindowLevel::Above => LayerLevel::Top,
        WindowLevel::Normal | WindowLevel::Fullscreen => LayerLevel::Normal,
    };
    let spec = create_memo(move || {
        Some(WindowSpec {
            id: shown,
            group: None,
            size: size.get(),
            placement: placement.clone(),
            title: None,
            icon: None,
            notice: None,
            role,
            level,
            fit: None,
        })
    });
    view! {
        <WindowLayer
            anchor={move || OverlayAnchor::Point(at.get())}
            placement=Placement::At
            inert_below=InertBelow::Nothing
            level={layer}
            contains_focus=false
            window={spec}
            on_report={on_report}
            open={move || hosted.get() || !covered.get()}
            on_escape={Callback::new(|()| false)}
            on_press_outside={Callback::empty()}
            on_closed_with_parent={Callback::empty()}
        >||
            <Frame
                width={move || Extent::px(size.get().x)}
                height={move || Extent::px(size.get().y)}
            >
                {content()}
            </Frame>
        </WindowLayer>
    }
}

/// Where `input` is in its window, if it is anywhere.
fn position(input: &beui::Input) -> Option<beui::Pos2> {
    match input {
        beui::Input::PointerMoved(at)
        | beui::Input::PointerRested(at)
        | beui::Input::Predicted(at)
        | beui::Input::PointerButton { pos: at, .. }
        | beui::Input::Touch { pos: at, .. }
        | beui::Input::Pen { pos: at, .. } => Some(*at),
        _ => None,
    }
}

/// `report`, of the document's window, as of the root's window `window` it shows.
fn in_root(report: WindowReport, window: WindowId) -> WindowReport {
    match report {
        WindowReport::Resized { size, .. } => WindowReport::Resized { window, size },
        WindowReport::Placed { placement, .. } => WindowReport::Placed { window, placement },
        WindowReport::Scaled {
            pixels_per_point, ..
        } => WindowReport::Scaled {
            window,
            pixels_per_point,
        },
        WindowReport::Rastered {
            pixels_per_point, ..
        } => WindowReport::Rastered {
            window,
            pixels_per_point,
        },
        WindowReport::Moved { origin, .. } => WindowReport::Moved { window, origin },
        WindowReport::Covered {
            left,
            top,
            right,
            bottom,
            ..
        } => WindowReport::Covered {
            window,
            left,
            top,
            right,
            bottom,
        },
        WindowReport::Focused { focused, .. } => WindowReport::Focused { window, focused },
        WindowReport::Closed(_) => WindowReport::Closed(window),
    }
}

/// How what a layer shows changed since it was drawn (`Shown::change`).
pub(crate) enum Change {
    Nothing,
    /// These parts of its surface, in its pixels.
    Parts(Vec<beui::Rect>),
    Whole,
}

/// Hands on the glass read for `drawn` to those of `layers` that are as they were.
pub(super) fn keep_glass(drawn: &[(Layer, Shown)], layers: &mut [(Layer, Shown)], eye: Eye) {
    for (layer, shown) in layers {
        let Shown::Glass(cut) = shown else { continue };
        let was = drawn.iter().find(|(was, _)| was.id == layer.id);
        if let Some((was, Shown::Glass(read))) = was
            && read.fits(eye)
            && looks_as(layer, was)
        {
            *cut = read.clone();
        }
    }
}

/// Where a frame changes a window, in its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Changed {
    /// What it shows.
    pub(crate) shown: beui::native::Region,
    /// What is under its topmost glass, or shows through that.
    pub(super) under: beui::native::Region,
    /// That or its topmost glass.
    pub(super) glazed: beui::native::Region,
}

/// Where showing `layers` in place of `drawn` changes a window `eye` sees, in its points: each layer
/// that came, went or moved, where it was and where it is, and of each in its place what it shows anew (`Shown::change`). Glass shows anew what changed under it near it. None
/// when the layers of both are not in the same order, or either is empty, which redraws the whole
/// window.
pub(crate) fn changed_area(
    drawn: &[(Layer, Shown)],
    layers: &[(Layer, Shown)],
    eye: Eye,
) -> Option<Changed> {
    if drawn.is_empty() != layers.is_empty() {
        return None;
    }
    let held = |among: &[(Layer, Shown)], id| among.iter().any(|(layer, _)| layer.id == id);
    let mut damage = beui::native::Region::NOTHING;
    let (mut under, mut glazed) = (damage, damage);
    // Whether a slab under this one came or went, or its layer began or ceased to be one, which has
    // each over it lie nearer or further.
    let mut relaid = false;
    let mut gone = drawn.iter().peekable();
    let mut leave = |damage: &mut beui::native::Region, relaid: &mut bool| {
        while let Some((was, showed)) = gone.next_if(|(was, _)| !held(layers, was.id)) {
            *damage = damage.union(around(showed.bounds(was, eye)));
            *relaid |= showed.glass().is_some();
        }
        gone.next()
    };
    for (layer, shown) in layers {
        let was = match held(drawn, layer.id) {
            true => Some(leave(&mut damage, &mut relaid).filter(|(was, _)| was.id == layer.id)?),
            false => None,
        };
        if let Some(glass) = shown.glass() {
            under = damage;
            damage = through_glass(damage, layer, glass, eye);
            if relaid {
                damage = damage.union(around(shown.bounds(layer, eye)));
            }
        }
        relaid |=
            was.is_some_and(|(_, showed)| showed.glass().is_some()) != shown.glass().is_some();
        damage = match was {
            Some(was) => changed_layer(damage, was, (layer, shown), eye),
            None => damage.union(around(shown.bounds(layer, eye))),
        };
        if shown.glass().is_some() {
            glazed = damage;
        }
    }
    leave(&mut damage, &mut relaid);
    Some(Changed {
        shown: damage,
        under,
        glazed,
    })
}

/// `damage` and where `layer`, which was `was`, changed.
fn changed_layer(
    damage: beui::native::Region,
    (was, showed): &(Layer, Shown),
    (layer, shown): (&Layer, &Shown),
    eye: Eye,
) -> beui::native::Region {
    if !looks_as(layer, was) {
        if let (Some(old), Some(new)) = (showed.glass(), shown.glass())
            && let Some(parts) = changed_glass((was, old), (layer, new), eye)
        {
            return parts
                .into_iter()
                .fold(damage, |damage, part| damage.union(around(part)));
        }
        return damage
            .union(around(showed.bounds(was, eye)))
            .union(around(shown.bounds(layer, eye)));
    }
    // Where it is drawn, on whole pixels: a part of it shows nowhere else.
    let scale = eye.pixels_per_point;
    let within = be_lib_glass::pixels(layer.bounds(), scale).scaled(scale.recip());
    match shown.change(showed) {
        Change::Nothing => damage,
        Change::Whole => damage.union(around(shown.bounds(layer, eye))),
        Change::Parts(parts) => parts.into_iter().fold(damage, |damage, part| {
            // A surface pixel shown scaled up blends into its neighbours' pixels
            // (bilinear sampling), as far as a surface pixel reaches in the window:
            // grown by one before it is mapped, a caret leaves no ghost mid-zoom.
            let part = part.expand(1.0).intersect(layer.clip);
            match part.is_positive() {
                true => damage.union(layer.to_window(part).expand(1.0).intersect(within).into()),
                false => damage,
            }
        }),
    }
}

/// Whether `layer` looks as it did as `was`, whatever input either takes, while it shows the same.
fn looks_as(layer: &Layer, was: &Layer) -> bool {
    let look = |layer: &Layer| {
        let (transform, clip) = (layer.transform, layer.clip);
        let edges = (layer.corner_radii, layer.opacity, layer.fill);
        (layer.surface, layer.size, transform, clip, edges)
    };
    look(layer) == look(was) && layer.effect == was.effect
}

/// A layer's damage `rect`, in the window's points, grown by a point: a layer at a fraction of a
/// pixel, or scaled, is drawn into the pixels its edges touch (and an upright quad is rounded to
/// whole pixels), which the exact rect leaves out, so a stale sliver stayed beside it.
fn around(rect: beui::Rect) -> beui::native::Region {
    rect.expand(1.0).into()
}

/// Why nothing the root and its apps would draw on has a device.
const NO_RENDERER: &str = "the window has no GPU renderer";

/// Starts the module `root` as the root on the window's device, which it and what it spawns draw
/// on, waking the host whenever it has something to step for. A window with no GPU renderer (`BEUI_RENDERER=none`) has no device to give: the root
/// and its apps are told they have none, draw nothing and show nothing, and still paint what
/// drive's `paint` asks of them.
///
/// It may start before the window does: the device it and its apps draw on is the display it
/// answers with, which `connect` connects once the window's setup has it, and until then they
/// load, link and wait for it once they reach the gpu.
///
/// It holds the network, timers on the frame clock, sound, and directories under `granted`, one per
/// name. It is told of `device` and `arguments`, starts the apps `warm_apps` ahead of their first
/// use, and goes on from what it had this device keep for it (`kept`). Under `sim`
/// the network and the clock are the test's and the root runs in its rounds (`Root::start`).
/// `recorder` hears it and its apps.
pub(super) fn start(
    root: &str,
    granted: std::path::PathBuf,
    device: be_wasm_root_api::Device,
    arguments: be_host_root::Arguments,
    warm_apps: Vec<String>,
    kept: Vec<u8>,
    sim: Option<&super::Sim>,
    background: bool,
    recorder: Option<Arc<dyn be_wasm_host::tape::Recorder>>,
) -> Result<(Root, be_wasm_host::Display), String> {
    let display = display(sim.is_some());
    let net = sim.map_or_else(be_lib_net::Native::default, |sim| sim.net.clone());
    let start = be_host_root::RootStart {
        display: display.clone(),
        granted,
        clock: sim.map_or_else(Default::default, |sim| sim.clock.clone()),
        net: Arc::new(net),
        audio: Arc::new(crate::audio::Device),
        // The root decides which instance is granted which, and the host serves it.
        platform: Arc::new(be_host_grants::platform_grant::platform()),
        recorder,
        device,
        arguments,
        process: None,
        warm_apps,
        kept,
    };
    let start = || be_host_root::start_root(root, start);
    let mut started = match sim {
        Some(sim) => be_wasm_guest_host::thread::paced(Arc::clone(&sim.pacer), start),
        None => start(),
    }?;
    if background {
        started = started.in_background();
    }
    Ok((started, display))
}

/// What a root and what it spawns draw on, which `connect_display` connects. A window with a GPU
/// renderer has a device, as one `simulated` does; the renderer is chosen before the window opens
/// (`BEUI_RENDERER`).
pub(super) fn display(simulated: bool) -> be_wasm_host::Display {
    let renders = std::env::var(beui_host::native::environment::RENDERER).as_deref() != Ok("none");
    match renders || simulated {
        true => be_wasm_host::Display::pending(),
        false => be_wasm_host::Display::none(NO_RENDERER.to_owned()),
    }
}

/// Connects the root started before the window (`start`) to the window's `setup`: its display
/// to the window's device (`connect_display`), and its wakes to the window's.
pub(super) fn connect(
    root: &mut Root,
    display: &be_wasm_host::Display,
    setup: &be_lib_window_system::app::Setup,
    simulated: bool,
) {
    connect_display(display, setup, simulated);
    let waker = setup.waker.clone();
    root.on_wake(move || waker.wake());
}

/// Connects `display` to the window's device, or under `sim` with no renderer to a stand-in for
/// one, which takes the root's and its apps' work and draws nothing (what they paint is asked of
/// them).
pub(super) fn connect_display(
    display: &be_wasm_host::Display,
    setup: &be_lib_window_system::app::Setup,
    simulated: bool,
) {
    match setup.get::<beui_renderer_wgpu::present::GpuSetup>() {
        Some(gpu) => display.connect(gpu.device.clone(), gpu.queue.clone()),
        None if simulated => {
            let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
            display.connect(device, queue);
        }
        None => display.fail(NO_RENDERER.to_owned()),
    }
}

/// What a layer of the root's frame shows: what the root or an app presented, or a program
/// window's picture.
#[derive(Clone)]
pub(crate) enum Shown {
    Texture(PresentedTexture),
    Window(WindowPicture),
    /// A surface of a root whose host does not draw (`Root::draws`), which only paints.
    Painted,
    /// Nothing but its layer's fill (`Layer::fill`): no surface, or one with nothing to show
    /// yet.
    Fill,
    /// Glass over what lies under it (`Layer::effect`).
    Glass(Cut),
}

impl Shown {
    /// Its layer's glass, if that is what it shows.
    fn glass(&self) -> Option<&Cut> {
        match self {
            Self::Glass(cut) => Some(cut),
            _ => None,
        }
    }

    /// Where `layer`, which shows it, may draw, in the window's points: glass past its panes too,
    /// where `eye` sees its sides.
    fn bounds(&self, layer: &Layer, eye: Eye) -> beui::Rect {
        match self.glass() {
            Some(glass) => glass.bounds(layer, eye),
            None => layer.bounds(),
        }
    }

    /// What it shows anew since `was`: nothing for the same present or picture, what a present
    /// changed of the one drawn just before it, and all of it otherwise. Presents are told apart
    /// by their serials, not their textures, since a surface alternates between two.
    fn change(&self, was: &Self) -> Change {
        match (self, was) {
            (Self::Texture(now), Self::Texture(was)) if now.serial == was.serial => Change::Nothing,
            (Self::Texture(now), Self::Texture(was)) if now.previous == Some(was.serial) => {
                match &now.changed {
                    Some(rects) => Change::Parts(
                        rects
                            .iter()
                            .map(|rect| {
                                beui::Rect::from_min_size(
                                    beui::pos2(rect.x as f32, rect.y as f32),
                                    beui::vec2(rect.width as f32, rect.height as f32),
                                )
                            })
                            .collect(),
                    ),
                    None => Change::Whole,
                }
            }
            (Self::Window(picture), Self::Window(was)) if picture.same(was) => Change::Nothing,
            // Drawn nowhere: what it paints is read afresh as it is painted.
            (Self::Painted, Self::Painted) => Change::Nothing,
            // Its fill is its layer's, which changed only if its layer did.
            (Self::Fill, Self::Fill) => Change::Nothing,
            // Its panes are its layer's. What shows through it is damaged by `changed_area`.
            (Self::Glass(_), Self::Glass(_)) => Change::Nothing,
            _ => Change::Whole,
        }
    }
}

/// The layer showing `surface`, one of a program window's surfaces, where the window's layer
/// shows the window: its texture's pixels mapped onto its rect in the window's logical pixels,
/// which are the window's layer's pixels, and clipped to what the window's layer shows. None
/// for a surface that shows nothing.
fn surface_layer(window: &Layer, surface: &PictureSurface) -> Option<Layer> {
    let size = surface.texture.size();
    let (width, height) = (size.width as f32, size.height as f32);
    let source = beui::Rect::from_min_max(
        beui::pos2(surface.uv.min.x * width, surface.uv.min.y * height),
        beui::pos2(surface.uv.max.x * width, surface.uv.max.y * height),
    );
    if source.width() <= 0.0 || source.height() <= 0.0 {
        return None;
    }
    let (across, down) = (
        surface.rect.width() / source.width(),
        surface.rect.height() / source.height(),
    );
    let into_window = be_lib_layers::Affine {
        xx: across,
        xy: 0.0,
        yx: 0.0,
        yy: down,
        x: surface.rect.min.x - source.min.x * across,
        y: surface.rect.min.y - source.min.y * down,
    };
    let transform = into_window.then(&window.transform);
    // What the window's layer shows, in the window's logical pixels, in the texture's: exact
    // however the window's layer is turned, as the surface is upright in the window.
    let shows = into_window.inverse()?.bounds(window.clip);
    Some(Layer {
        size: (size.width, size.height),
        transform,
        clip: source.intersect(shows),
        corner_radii: [0.0; 4],
        opacity: window.opacity * surface.alpha.clamp(0.0, 1.0),
        fill: None,
        ..window.clone()
    })
}

/// The surfaces of the root's frame the window shows, bottom first, each with what it shows.
pub(super) struct ShownLayers {
    /// Shared with `Surfaces`, which changes them and redraws where they changed.
    layers: Rc<RefCell<Vec<(Layer, Shown)>>>,
    quads: Quads,
    /// What the root's own surfaces painted when drive last asked, by their ids.
    paintings: Rc<RefCell<BTreeMap<u64, Painting>>>,
    /// A pixel of each fill color drawn so far, for the renderer that made it, which a fill's
    /// quad stretches over the layer's clip.
    fills: RefCell<Vec<(u64, [u8; 4], wgpu::Texture)>>,
    /// What its pipeline is made through (`Display::making`).
    display: be_wasm_host::Display,
    glazier: Rc<Glazier>,
    /// Shared with `Surfaces`, which lets go of it while the window is hidden.
    glazed: Rc<RefCell<Glazed>>,
}

/// The layers of glass among `layers`.
fn glass(layers: &[(Layer, Shown)]) -> impl Iterator<Item = (&Layer, &Cut)> {
    let layers = layers.iter();
    layers.filter_map(|(layer, shown)| Some((layer, shown.glass()?)))
}

fn slabs(
    layers: &[(Layer, Shown)],
) -> impl Iterator<Item = (&Layer, &be_lib_ui_types::effect::EffectSlab)> {
    glass(layers).filter_map(|(layer, _)| Some((layer, layer.effect.as_ref()?)))
}

/// Whether the slabs of `layers` are those of `drawn`, all of them, or all under the topmost, which
/// is another now. None if others changed.
fn slabs_kept(drawn: &[(Layer, Shown)], layers: &[(Layer, Shown)]) -> Option<bool> {
    let (was, is): (Vec<_>, Vec<_>) = (slabs(drawn).collect(), slabs(layers).collect());
    if was == is {
        return Some(true);
    }
    let ((was, under), (is, same)) = (was.split_last()?, is.split_last()?);
    (was.0.id == is.0.id && under == same).then_some(false)
}

impl ShownLayers {
    pub(super) fn new(
        layers: Rc<RefCell<Vec<(Layer, Shown)>>>,
        paintings: Rc<RefCell<BTreeMap<u64, Painting>>>,
        display: be_wasm_host::Display,
        glazier: Rc<Glazier>,
        glazed: Rc<RefCell<Glazed>>,
    ) -> Self {
        Self {
            layers,
            quads: Quads::default(),
            paintings,
            fills: RefCell::default(),
            display,
            glazier,
            glazed,
        }
    }

    /// Its layers may have other glass than it drew last.
    pub(super) fn moved(&self) {
        self.glazed.borrow_mut().moved();
    }

    /// Lets go of the pixels made for another renderer, and of what `layers` no longer fill: a
    /// fill that fades is another at every step.
    fn keep_pixels(&self, renderer: u64, layers: &[(Layer, Shown)]) {
        self.fills.borrow_mut().retain(|(made_for, color, _)| {
            let filled = |layer: &Layer| {
                let mut panes = layer.effect.iter().flat_map(|slab| &slab.panes);
                layer.fill == Some(*color) || panes.any(|pane| pane.fill == *color)
            };
            *made_for == renderer && layers.iter().any(|(layer, _)| filled(layer))
        });
    }

    /// A texture of one pixel of `fill`, premultiplied, made once for `renderer`.
    fn fill_pixel(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: u64,
        fill: [u8; 4],
    ) -> wgpu::Texture {
        let mut fills = self.fills.borrow_mut();
        if let Some((.., texture)) = fills.iter().find(|(_, color, _)| *color == fill) {
            return texture.clone();
        }
        let size = wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a layer's fill"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let [red, green, blue, alpha] = fill;
        let premultiplied =
            |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
        queue.write_texture(
            texture.as_image_copy(),
            &[
                premultiplied(red),
                premultiplied(green),
                premultiplied(blue),
                alpha,
            ],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            size,
        );
        fills.push((renderer, fill, texture.clone()));
        texture
    }
}

/// The part of `layer`'s clip its surface shows: within the surface's size, which the clip may
/// reach past where the layer's fill shows alone.
fn within_surface(layer: &Layer) -> Layer {
    let surface = beui::Rect::from_min_max(
        beui::Pos2::ZERO,
        beui::pos2(layer.size.0 as f32, layer.size.1 as f32),
    );
    Layer {
        clip: layer.clip.intersect(surface),
        ..layer.clone()
    }
}

impl Paints for ShownLayers {
    /// Each of the root's surfaces' paintings where its layer shows it in the window, bottom
    /// first: its own by their surfaces' ids, and its apps' screens and anchored views, which their paintings
    /// come through the root for (projects/be3/plans/host_as_platform_adapter.md, Other moves), by their
    /// layers' ids.
    fn painting(&self, _rect: beui::Rect) -> Option<Painting> {
        let paintings = self.paintings.borrow();
        // Each layer with what it painted: the root's and its apps' surfaces as they painted
        // when drive asked, and each of a program window's surfaces as its texture holds it.
        let mut painted: Vec<(Layer, Option<std::borrow::Cow<'_, Painting>>)> = Vec::new();
        let layers = self.layers.borrow();
        for (layer, shown) in layers.iter() {
            if let Shown::Window(picture) = shown {
                for (index, surface) in picture.surfaces.iter().enumerate() {
                    let (Some(placed), Some(pixels)) = (
                        surface_layer(layer, surface),
                        picture.pixels(&surface.texture),
                    ) else {
                        continue;
                    };
                    let key = std::hash::BuildHasher::hash_one(
                        &std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default(),
                        (layer.id.0, index),
                    );
                    painted.push((
                        placed,
                        Some(std::borrow::Cow::Owned(texture_painting(key, pixels))),
                    ));
                }
                continue;
            }
            // A layer with nothing painted yet still shows its fill.
            let painting = beui_root_painting::key(layer).and_then(|key| paintings.get(&key));
            if painting.is_some() || layer.fill.is_some() || layer.effect.is_some() {
                painted.push((layer.clone(), painting.map(std::borrow::Cow::Borrowed)));
            }
        }
        Some(beui_root_painting::compose(&painted, super::painting::kept))
    }
}

/// A painting of `pixels` filling its frame, one pixel a pixel, as the texture `key` names.
fn texture_painting(key: u64, pixels: Pixels) -> Painting {
    use beui::native::painting::{Content, Fade, Primitive, Triangle, Vertex};
    let [width, height] = pixels.size.map(|side| side as f32);
    let corner = |x: f32, y: f32, u: f32, v: f32| Vertex {
        pos: [x, y],
        uv: [u, v],
        color: [255; 4],
    };
    let (a, b, c, d) = (
        corner(0.0, 0.0, 0.0, 0.0),
        corner(width, 0.0, 1.0, 0.0),
        corner(width, height, 1.0, 1.0),
        corner(0.0, height, 0.0, 1.0),
    );
    Painting {
        frame: beui::native::painting::Frame {
            size: pixels.size,
            pixels_per_point: 1.0,
            background: [0; 4],
            primitives: vec![Primitive {
                clip: [0.0, 0.0, width, height],
                fade: Fade::NONE,
                rounds: Vec::new(),
                content: Content::Mesh(vec![
                    Triangle {
                        texture: key,
                        corners: [a, b, c],
                    },
                    Triangle {
                        texture: key,
                        corners: [a, c, d],
                    },
                ]),
            }],
        },
        textures: BTreeMap::from([(key, pixels)]),
    }
}

impl Draw for ShownLayers {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        at: DrawAt,
    ) {
        let pipelines = Pipelines::of(device, at.renderer);
        pipelines.pipeline_by(at.format, |make| self.display.making(make));
        let mut steps = Vec::new();
        let layers = self.layers.borrow();
        self.keep_pixels(at.renderer, &layers);
        let glass = match slabs(&layers).next() {
            Some(_) => self.glazier.glass(device, &self.display),
            None => None,
        };
        let mut slabs = 0;
        for (layer, shown) in layers.iter() {
            // Its fill first, over its whole clip, under its surface.
            if let Some(fill) = layer
                .fill
                .filter(|fill| fill[3] > 0 && layer.clip.is_positive())
            {
                let pixel = self.fill_pixel(device, queue, at.renderer, fill);
                let quad = Quad {
                    uv: [0.0, 0.0, 1.0, 1.0],
                    srgb_encoded: true,
                    ..compose::quad(layer, layer.size, at.pixels_per_point, [0.0; 2])
                };
                steps.push(Step::Quad(pipelines.bind(&pixel), quad));
            }
            if let (Some(_), Shown::Glass(cut)) = (&glass, shown) {
                // One none of which shows is laid among the others, and drawn nowhere.
                if cut.shows(layer, glass::seen_by(at)) {
                    steps.push(Step::Glass(slabs));
                }
                slabs += 1;
                continue;
            }
            // An effect not drawn shows what fills each of its panes.
            for pane in layer.effect.iter().flat_map(|slab| &slab.panes) {
                let filled = Layer {
                    clip: pane.rect.intersect(layer.clip),
                    ..layer.clone()
                };
                if filled.clip.is_positive() && pane.fill[3] > 0 {
                    let scale = layer.transform.across().length() * at.pixels_per_point;
                    let quad = Quad {
                        uv: [0.0, 0.0, 1.0, 1.0],
                        srgb_encoded: true,
                        corner_radii: pane.radii.map(|radius| radius * scale),
                        ..compose::quad(&filled, filled.size, at.pixels_per_point, [0.0; 2])
                    };
                    let pixel = self.fill_pixel(device, queue, at.renderer, pane.fill);
                    steps.push(Step::Quad(pipelines.bind(&pixel), quad));
                }
            }
            let layer = &within_surface(layer);
            if !layer.clip.is_positive() {
                continue;
            }
            match shown {
                Shown::Texture(PresentedTexture { texture, .. }) => {
                    // The root names the layer at the size its surface painted, which the
                    // texture holds at its top left and may be larger than.
                    let held = (texture.width(), texture.height());
                    let quad = Quad {
                        // An app presents sRGB-encoded values.
                        srgb_encoded: true,
                        ..compose::quad(layer, held, at.pixels_per_point, [0.0; 2])
                    };
                    steps.push(Step::Quad(pipelines.bind(texture), quad));
                }
                // Each of a program window's surfaces.
                Shown::Window(picture) => {
                    for surface in &picture.surfaces {
                        let Some(placed) = surface_layer(layer, surface) else {
                            continue;
                        };
                        let mut quad = Quad {
                            opaque: surface.opaque,
                            ..compose::quad(&placed, placed.size, at.pixels_per_point, [0.0; 2])
                        };
                        // On whole pixels when upright, so a
                        // buffer drawn one texel a pixel stays sharp.
                        if quad.rotation == 0.0 {
                            let [left, top, right, bottom] = quad.rect;
                            let (left, top) = (left.round(), top.round());
                            quad.rect = [
                                left,
                                top,
                                left + (right - quad.rect[0]).round(),
                                top + (bottom - quad.rect[1]).round(),
                            ];
                        }
                        steps.push(Step::Quad(pipelines.bind(&surface.texture), quad));
                    }
                }
                Shown::Painted | Shown::Fill | Shown::Glass(_) => {}
            }
        }
        let mut glazed = self.glazed.borrow_mut();
        let glazes = steps.iter().any(|step| matches!(step, Step::Glass(_)));
        match glass.as_ref().filter(|_| glazes) {
            Some(made) => {
                pipelines.pipeline_by(be_lib_glass::FORMAT, |_| made.quads.clone());
                let drawing = (&*self.glazier, &made.glass);
                let onto = (&*pipelines, queue);
                steps = vec![glazed.draw(drawing, onto, encoder, &steps, &layers, at)];
            }
            None => glazed.forget(),
        }
        self.quads.prepare(
            &pipelines,
            queue,
            at.format,
            [at.screen.x, at.screen.y],
            steps.iter().filter_map(|step| match step {
                Step::Quad(texture, quad) => Some((
                    texture,
                    Quad {
                        clip: at.clip,
                        ..*quad
                    },
                )),
                Step::Glass(_) => None,
            }),
        );
    }

    fn paint(&self, pass: &mut wgpu::RenderPass<'_>, _at: DrawAt) {
        self.quads.paint(pass);
        self.glazed.borrow_mut().shown();
        // Each program window shown hears so, as when its view draws it.
        for (_, shown) in self.layers.borrow().iter() {
            if let Shown::Window(picture) = shown {
                picture.painted();
            }
        }
    }
}
