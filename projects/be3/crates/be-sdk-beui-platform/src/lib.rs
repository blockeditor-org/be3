mod escaped;
mod fonts;
mod input;
mod platform;
mod surface;

use be_lib_stable_hash::{HashMap, HashSet};
use std::error::Error;

use be_lib_window_system::app::{SafeArea, Setup, Waker};
use be_lib_window_system::window::WindowState;
use be_sdk::accesskit::{ActionRequest, Affine, TreeUpdate};
use be_sdk::driver::{Damage, Driver, Ran, Regions, Surface, Surfaces};
use be_sdk::{
    Description, Editor, EffectSlab, Frame, HostView, Input, Module, PressClaim, ShownView,
    Stopped, TimedInput, ViewHandler, ViewId, ViewPlacement, ViewRef,
};
#[cfg(target_arch = "wasm32")]
use be_sdk::{PaintTarget, SurfaceGpu, SurfaceRect};
use beui_core::context::{Context, WindowOpening};
use beui_core::document::Document;
use beui_core::frame_output::FrameOutput;
use beui_core::program::Program;
use beui_core::window::WindowHosting;
use beui_runner::renderer::Loaded;
use beui_runner::{Incoming, Place, Runner};
use beui_types::geometry::Region;
use beui_types::window::{
    HostPlacement, WindowId, WindowPlacement, WindowReport, WindowRequest, WindowRequests,
};
use beui_types::{ActionGroup, Pos2, Rect, Sides, Vec2, vec2};

use be_sdk_beui_platform_api::{
    AppRuntime, View, ViewRunner, Views, anchored_layer, anchored_view, window_view,
};
use beui_host::styled::Root;
use platform::HostPlatform;
use surface::{ModuleRenderer, Painter, note};

struct Runtime;

impl AppRuntime for Runtime {
    fn launch(
        &self,
        module: &Module,
        program: Box<dyn Program>,
    ) -> Result<Box<dyn ViewHandler>, Box<dyn Error>> {
        Ok(Box::new(launch(module, fonts::context(), program)?))
    }

    fn build(&self, root: Box<dyn FnOnce() -> Root>) -> Document {
        beui_host::native::build(root)
    }

    fn context(&self) -> Context {
        fonts::context()
    }

    fn use_bundled_fonts(&self) {
        fonts::use_bundled();
    }

    fn runner<'a>(&self, handler: &'a mut dyn ViewHandler) -> Option<&'a mut dyn ViewRunner> {
        Some(Driver::<ModuleRunner>::of(handler)?.regions_mut())
    }
}

// unsafe(ffi)
#[unsafe(no_mangle)]
fn __be3_beui_app_runtime() -> &'static dyn AppRuntime {
    &Runtime
}

/// Runs `program` as the app: beui's runner, stepped by the host's calls.
fn launch(
    module: &Module,
    context: Context,
    program: Box<dyn Program>,
) -> Result<Driver<ModuleRunner>, Box<dyn Error>> {
    let views = Views::default();
    let mut runner = Runner::new(context, program);
    // An app's async memos run on be-sdk's executor, which its host calls answer on,
    // not on the runner's; installed before the program's setup makes any.
    beui_reactive::spawn_with(|future| {
        be_sdk_api::ops::guest::spawn(future);
        Ok(())
    });
    runner
        .context()
        .windows()
        .set_window_hosting(WindowHosting::Placed);
    runner.context().windows().set_shows_main(false);
    let waker = module.waker();
    let loaded = Loaded {
        renderer: Box::new(ModuleRenderer),
        fonts: None,
    };
    let woken = waker.clone();
    let mut setup = Setup::new(Waker::new(move || waker.wake()));
    setup.provide(views.clone());
    runner.start(loaded, setup)?;
    let mut handler = ModuleRunner {
        runner,
        views,
        windows: HashMap::default(),
        sized: HashMap::default(),
        origins: HashMap::default(),
        actions: Vec::new(),
        actions_version: 0,
        sent_actions: HashMap::default(),
        sent_nodes: HashMap::default(),
        focused: HashSet::default(),
        focus_told: HashMap::default(),
        waker: woken,
        unlisted: HashSet::default(),
        listed: HashSet::default(),
        toggles: HashMap::default(),
        toggled: 0,
        floated: HashMap::default(),
        asks: Vec::new(),
        escaped: HashMap::default(),
        effects: HashMap::default(),
        spaces: HashMap::default(),
        placements: HashMap::default(),
        held: Vec::new(),
        ratio: 1.0,
    };
    // An app holds no keyboard until its host gives one of its views the keyboard
    // (`Input::Focus` below): a view opened beside the focused one, or in a window
    // behind, does not have it.
    handler.runner.push(Incoming::logical(Input::Focus(false)));
    Ok(Driver::new(handler))
}

struct ModuleRunner {
    runner: Runner,
    views: Views,
    windows: HashMap<ViewRef, WindowId>,
    sized: HashMap<WindowId, Laid>,
    origins: HashMap<WindowId, Pos2>,
    /// Every window's actions as the document last published them, at which of the context's
    /// `actions_version`.
    actions: Vec<ActionGroup>,
    actions_version: u64,
    /// What each view last sent of them, at which change.
    sent_actions: HashMap<ViewRef, (SentActions, Vec<be_sdk::Action>)>,
    /// Each described view's accessibility tree as its host holds it, so a description sends
    /// what changed (`SentTree`), with the `describe` number it was sent under: a new one means
    /// the host holds none.
    sent_nodes: HashMap<ViewRef, (u64, be_sdk_api::SentTree)>,
    focused: HashSet<ViewRef>,
    /// The window each view in `focused` was told to the document as focused in: a view given
    /// the keyboard before the app matched it a window is told once it is (`tell_focus`).
    focus_told: HashMap<ViewRef, WindowId>,
    /// Wakes the app to step again, which asks the host for a frame (`frame-needed`).
    waker: be_sdk::Waker,
    /// The views in `focused` the last frame did not list yet.
    unlisted: HashSet<ViewRef>,
    /// The views the last frame listed.
    listed: HashSet<ViewRef>,
    toggles: HashMap<ViewRef, u32>,
    toggled: u32,
    floated: HashMap<WindowId, Floated>,
    asks: Vec<(ViewRef, be_sdk_api::WindowRequest)>,
    escaped: HashMap<ViewRef, Vec<escaped::Shown>>,
    /// The slabs each view's last frame lay on.
    effects: HashMap<ViewRef, Vec<EffectSlab>>,
    spaces: HashMap<ViewRef, be_sdk_api::AnchorSpace>,
    placements: HashMap<ViewRef, ViewPlacement>,
    /// Input that waits for the app's next frame: input for a view the host announced after
    /// the app's last frame, whose window that frame opens, and everything heard after it, so
    /// the runner hears it all in the order it came.
    held: Vec<Held>,
    ratio: f32,
}

/// What a pointer is over that a press on another view holds.
#[derive(Clone, Copy)]
enum Over {
    View(ViewRef, Pos2),
    /// The anchored view that is this layer, in the points of its host.
    Layer(u64, Pos2),
}

/// Input held for the next frame (`ModuleRunner::held`).
enum Held {
    /// Input of the view `region`, over `over`.
    View {
        region: ViewRef,
        over: Option<Over>,
        incoming: Incoming,
    },
    /// Input already routed, held only to keep its place.
    Routed(Incoming),
}

/// What a view's actions were last worked out from: the context's `actions_version` and the
/// view's window.
type SentActions = (u64, Option<WindowId>);

struct Floated {
    region: ViewRef,
    shown: bool,
    placement: Option<String>,
}

impl ViewRunner for ModuleRunner {
    fn context(&self) -> &Context {
        self.runner.context()
    }

    fn window(&self, region: ViewRef) -> Option<WindowId> {
        self.windows.get(&region).copied()
    }

    fn take_output(&mut self) -> Option<FrameOutput> {
        self.runner.take_output()
    }
}

/// How large a view's window is, and the pixels per point it is laid out and drawn at.
#[derive(Clone, Copy, PartialEq)]
struct Laid {
    size: Vec2,
    scale: f32,
    raster: f32,
}

impl ModuleRunner {
    fn ratio(&self, regions: &[ShownView]) -> f32 {
        let scale = regions.first().map_or(1.0, |region| region.scale_factor);
        let context = self.runner.context();
        context.set_pixels_per_point(scale);
        self.runner.windows()[0].reports.scaled(scale);
        scale / context.pixels_per_point()
    }

    fn show(&mut self, regions: &[ShownView], ratio: f32) {
        self.views.set(
            regions
                .iter()
                .filter(|region| !region.view.is_window())
                .map(|region| View {
                    id: region.id(),
                    placement: region.view.placement,
                    block: region.block,
                    size: region.rect.size() * ratio,
                    scale_factor: region.scale_factor,
                    ratio,
                    frame: region.frame,
                    docked: region.docked,
                    fit: region.fit,
                    insets: Sides::new(
                        region.insets.left * ratio,
                        region.insets.top * ratio,
                        region.insets.right * ratio,
                        region.insets.bottom * ratio,
                    ),
                    keyboard: region.insets.keyboard * ratio,
                    hidden: region.hidden,
                })
                .collect(),
        );
        let shown = |id: &ViewRef| regions.iter().any(|region| region.id() == *id);
        self.float(regions);
        self.windows.retain(|id, _| shown(id));
        self.views.set_openings(
            self.runner.context(),
            regions
                .iter()
                .map(|region| {
                    let opening = WindowOpening {
                        size: region.rect.size() * ratio,
                        pixels_per_point: region.scale_factor / ratio,
                        effect: escaped::hosted(&region.effects.under),
                        layer_space: escaped::space_of(region, ratio),
                    };
                    (region.id(), opening)
                })
                .collect(),
        );
        // A focused view that closed takes the keyboard with it. One given the keyboard before
        // it is first listed keeps it until it is.
        let had_keyboard = !self.focused.is_empty();
        let listed = std::mem::replace(
            &mut self.listed,
            regions.iter().map(|region| region.id()).collect(),
        );
        let stale = std::mem::take(&mut self.unlisted);
        let before = self.focused.clone();
        self.focused
            .retain(|id| shown(id) || (!listed.contains(id) && !stale.contains(id)));
        // Its window hears it lost the keyboard, and keeps the focus for it: a dock tab hidden
        // while its text had the caret gets it back when it is shown and given the keyboard
        // again, though the host's `Focus(false)` came once it had no window to tell.
        for id in before.difference(&self.focused) {
            if let Some(window) = self.focus_told.remove(id) {
                self.runner.push(Incoming::Window(WindowReport::Focused {
                    window,
                    focused: false,
                }));
            }
        }
        // One still not listed by the next frame closed before it ever showed.
        self.unlisted = self
            .focused
            .iter()
            .filter(|id| !shown(id))
            .copied()
            .collect();
        if had_keyboard && self.focused.is_empty() {
            self.runner.push(Incoming::logical(Input::Focus(false)));
        }
        self.tell_keyboard();
        self.toggles.retain(|id, _| shown(id));
        let windows: HashSet<WindowId> = self.windows.values().copied().collect();
        self.sized.retain(|window, _| windows.contains(window));
        self.origins.retain(|window, _| windows.contains(window));
        self.escaped.retain(|id, _| shown(id));
        self.effects.retain(|id, _| shown(id));
        self.spaces = regions
            .iter()
            .filter_map(|region| Some((region.id(), region.anchor_space?)))
            .collect();
        self.placements = regions
            .iter()
            .map(|region| (region.id(), region.view.placement))
            .collect();
        for region in regions {
            let id = region.id();
            if let Some(window) = self.windows.get(&id).copied() {
                let context = self.runner.context();
                (context.windows()).set_layer_space(window, escaped::space_of(region, ratio));
                let effect = escaped::hosted(&region.effects.under);
                context.windows().set_hosted_effect(window, effect);
                let raster = match region.raster.is_finite() && region.raster > 0.0 {
                    true => region.raster,
                    false => region.scale_factor,
                };
                let sized = Laid {
                    size: region.rect.size() * ratio,
                    scale: region.scale_factor / ratio,
                    raster: raster / ratio,
                };
                if self.sized.insert(window, sized) != Some(sized) {
                    self.runner.push(Incoming::Window(WindowReport::Resized {
                        window,
                        size: sized.size,
                    }));
                    self.runner.push(Incoming::Window(WindowReport::Scaled {
                        window,
                        pixels_per_point: sized.scale,
                    }));
                    self.runner.push(Incoming::Window(WindowReport::Rastered {
                        window,
                        pixels_per_point: sized.raster,
                    }));
                }
                if let Some(origin) = region.origin {
                    let origin = Pos2::ZERO + origin.to_vec2() * ratio;
                    if self.origins.insert(window, origin) != Some(origin) {
                        self.runner
                            .push(Incoming::Window(WindowReport::Moved { window, origin }));
                    }
                }
            }
        }
    }

    fn float(&mut self, regions: &[ShownView]) {
        let mut gone = Vec::new();
        for (window, floated) in &mut self.floated {
            match regions.iter().find(|region| region.id() == floated.region) {
                Some(region) => {
                    floated.shown = true;
                    self.windows.insert(floated.region, *window);
                    if region.host_place != floated.placement {
                        floated.placement.clone_from(&region.host_place);
                        if let Some(placement) = &region.host_place {
                            self.runner.push(Incoming::Window(WindowReport::Placed {
                                window: *window,
                                placement: HostPlacement(placement.clone()),
                            }));
                        }
                    }
                }
                None if floated.shown => gone.push(*window),
                None => {}
            }
        }
        for window in gone {
            self.floated.remove(&window);
            self.windows.retain(|_, held| *held != window);
            self.sized.remove(&window);
            self.runner
                .push(Incoming::Window(WindowReport::Closed(window)));
        }
        self.views.set_floated(
            self.floated
                .iter()
                .filter(|(_, floated)| floated.shown)
                .map(|(window, floated)| (floated.region, *window))
                .collect(),
        );
    }

    fn region_of(&self, window: WindowId) -> Option<ViewRef> {
        self.windows
            .iter()
            .find(|(_, held)| **held == window)
            .map(|(id, _)| *id)
    }

    fn ask(
        &mut self,
        request: WindowRequest,
        ratio: f32,
        regions: &[ShownView],
        active: Option<ViewRef>,
    ) {
        use be_sdk_api::WindowRequest as Ask;
        let to_region = |size: Vec2| be_sdk_api::Vec2 {
            x: size.x / ratio,
            y: size.y / ratio,
        };
        let window = request.window();
        match request {
            WindowRequest::Open {
                window,
                placement,
                size,
                level,
                ..
            } => {
                let opener = match &placement {
                    WindowPlacement::Over { window, .. } => self.region_of(*window),
                    _ => None,
                }
                .or(active)
                .filter(|id| regions.iter().any(|region| region.id() == *id))
                .or_else(|| {
                    regions
                        .iter()
                        .find(|region| region.windows)
                        .map(ShownView::id)
                });
                let Some(opener) = opener else {
                    return;
                };
                let placement = self.placement_of(placement, ratio);
                let region = ViewRef {
                    instance: opener.instance,
                    view: window_view(window),
                };
                self.floated.insert(
                    window,
                    Floated {
                        region,
                        shown: false,
                        placement: None,
                    },
                );
                self.asks.push((
                    opener,
                    Ask::Open(be_sdk_api::WindowOpen {
                        view: window_view(window),
                        screen: be_sdk_api::ScreenId(0),
                        opener,
                        placement,
                        size: to_region(size),
                        level,
                    }),
                ));
            }
            _ if !self.floated.contains_key(&window) => {}
            WindowRequest::BeginMove(window) => {
                self.push_ask(window, Ask::BeginMove(window_view(window)))
            }
            WindowRequest::Raise(window) => self.push_ask(window, Ask::Raise(window_view(window))),
            WindowRequest::BeginResize { window, edge } => self.push_ask(
                window,
                Ask::BeginResize(be_sdk_api::WindowResizeBegin {
                    view: window_view(window),
                    edge,
                }),
            ),
            WindowRequest::Resize { window, size } => self.push_ask(
                window,
                Ask::Resize(be_sdk_api::WindowResize {
                    view: window_view(window),
                    size: to_region(size),
                }),
            ),
            WindowRequest::Close(window) => {
                self.push_ask(window, Ask::Close(window_view(window)));
                self.floated.remove(&window);
            }
            WindowRequest::Place { window, placement } => {
                let placement = self.placement_of(placement, ratio);
                self.push_ask(
                    window,
                    Ask::Place(be_sdk_api::WindowPlace {
                        view: window_view(window),
                        placement,
                    }),
                );
            }
        }
    }

    fn placement_of(&self, placement: WindowPlacement, ratio: f32) -> be_sdk_api::WindowPlacement {
        match placement {
            WindowPlacement::AtPointer => be_sdk_api::WindowPlacement::AtPointer,
            WindowPlacement::Over { window: over, at } => match self.region_of(over) {
                Some(region) => be_sdk_api::WindowPlacement::Over(be_sdk_api::WindowOver {
                    view: region,
                    at: Pos2::new(at.x / ratio, at.y / ratio),
                }),
                None => be_sdk_api::WindowPlacement::AtPointer,
            },
            WindowPlacement::Host(HostPlacement(placement)) => {
                be_sdk_api::WindowPlacement::Host(placement)
            }
        }
    }

    fn push_ask(&mut self, window: WindowId, ask: be_sdk_api::WindowRequest) {
        if let Some(floated) = self.floated.get(&window) {
            self.asks.push((floated.region, ask));
        }
    }

    /// Has the document tell the whole of each view the host holds no tree of, and only of those.
    fn describe_views(&mut self, regions: &[ShownView]) {
        for region in regions {
            let id = region.id();
            let Some(describe) = region.describe else {
                continue;
            };
            let sent = self.sent_nodes.get(&id);
            if sent.is_some_and(|(held, _)| *held == describe) {
                continue;
            }
            // One with no window yet is all new in the frame that opens it, as an anchored one is.
            if let Some(window) = self.windows.get(&id).copied() {
                self.runner.context().accessibility().describe_whole(window);
            }
        }
    }

    fn match_windows(&mut self, ratio: f32, regions: &[ShownView], active: Option<ViewRef>) {
        let Some(output) = self.runner.output() else {
            return;
        };
        let requests = output.window_requests.clone();
        let hosted = self.runner.context().windows().opens_windows();
        for request in requests {
            match &request {
                WindowRequest::Open {
                    window,
                    placement: WindowPlacement::Host(placement),
                    ..
                } if self.views.placed(placement).is_some() => {
                    if let Some(id) = self.views.placed(placement) {
                        self.windows.insert(id, *window);
                    }
                    continue;
                }
                WindowRequest::Close(window) if !self.floated.contains_key(window) => {
                    self.windows.retain(|_, held| held != window);
                    self.sized.remove(window);
                    continue;
                }
                _ => {}
            }
            if hosted {
                self.ask(request, ratio, regions, active);
            }
        }
    }

    /// Hands the runner the input held for this frame, now that it has opened the windows of
    /// the views announced before it, in the order it came, and says whether any reached it.
    fn release_held(&mut self) -> bool {
        let mut released = false;
        for held in std::mem::take(&mut self.held) {
            match held {
                Held::Routed(incoming) => {
                    self.runner.push(incoming);
                    released = true;
                }
                Held::View {
                    region,
                    over,
                    incoming,
                } => released |= self.push_for(region, over, incoming),
            }
        }
        released
    }

    /// Hands the runner input for `region`, whose pointer is over `over`, and says whether it took
    /// it. Input goes to the region's window, else that of what it is over, so a press that moved
    /// over another view is released where it was pressed. Pointer input for neither has nowhere
    /// to go and is dropped, never sent to another view's window; keys, text and modifiers change
    /// state every window shares, so they go in as they are.
    fn push_for(&mut self, region: ViewRef, over: Option<Over>, incoming: Incoming) -> bool {
        let over = over.and_then(|over| match over {
            Over::View(view, pos) => Some(Place::Window(self.windows.get(&view).copied()?, pos)),
            Over::Layer(layer, pos) => Some(Place::Layer(layer, pos)),
        });
        let incoming = match (self.windows.get(&region).copied(), over) {
            _ if matches!(incoming, Incoming::Layer { .. }) => incoming.over(over),
            (Some(window), over) => incoming.in_window(window).over(over),
            // The view it pressed is gone, so it is let go of where it is.
            (None, Some(over)) => input::only_over(incoming, over),
            (None, None) if incoming.points_into_window() => return false,
            (None, None) => incoming,
        };
        self.runner.push(incoming);
        true
    }

    /// Hands the runner input already routed, unless input before it is held for the next
    /// frame, in which case it waits behind that.
    fn send(&mut self, incoming: Incoming) {
        match self.held.is_empty() {
            true => self.runner.push(incoming),
            false => self.held.push(Held::Routed(incoming)),
        }
    }

    /// Tells the document a window is focused once the app has matched it to a view that has
    /// the keyboard: a view the host gives the keyboard before its window is open (a dock tab's
    /// view shown again, given it at once) hears `Input::Focus` while it has no window to tell,
    /// and its window would otherwise never hear it, leaving the focus wherever it was.
    /// The next frame takes in what it tells, so it wakes the app to ask the host for one.
    fn tell_focus(&mut self) {
        let untold: Vec<(ViewRef, WindowId)> = self
            .focused
            .iter()
            .filter_map(|id| Some((*id, *self.windows.get(id)?)))
            .filter(|(id, window)| self.focus_told.get(id) != Some(window))
            .collect();
        if !untold.is_empty() {
            self.waker.wake();
        }
        for (id, window) in untold {
            self.focus_told.insert(id, window);
            self.send(Incoming::Window(WindowReport::Focused {
                window,
                focused: true,
            }));
        }
        self.focus_told.retain(|id, _| self.focused.contains(id));
    }

    fn keyboard_view(&self) -> Option<ViewRef> {
        let keyboard = self.runner.context().windows().keyboard_window();
        self.windows
            .iter()
            .find(|(_, window)| **window == keyboard)
            .map(|(id, _)| *id)
    }

    fn count_toggles(&mut self, regions: &[ShownView], active: Option<ViewRef>) {
        let Some(output) = self.runner.output() else {
            return;
        };
        let toggled = output.main().window.requests.keyboard_toggles;
        let asked = toggled.wrapping_sub(std::mem::replace(&mut self.toggled, toggled));
        if asked == 0 {
            return;
        }
        let shown = |id: &ViewRef| regions.iter().any(|region| region.id() == *id);
        let Some(view) = active
            .filter(shown)
            .or_else(|| self.keyboard_view())
            .or_else(|| regions.first().map(ShownView::id))
        else {
            return;
        };
        let count = self.toggles.entry(view).or_default();
        *count = count.wrapping_add(asked);
    }

    fn requests(&mut self, id: ViewRef, keyboard: Option<ViewRef>, ratio: f32) -> WindowRequests {
        let Some(output) = self.runner.output() else {
            return WindowRequests::default();
        };
        let window = self.windows.get(&id).copied();
        let mut state = window
            .and_then(|window| output.window(window))
            .map_or_else(WindowState::default, |output| output.window.clone());
        let main = &output.main().window.requests;
        if keyboard == Some(id) {
            if state.requests.ime.is_none() {
                state.requests.ime.clone_from(&main.ime);
            }
            state.requests.pointer_locked |= main.pointer_locked;
            state.requests.handles_back = main.handles_back;
            state.requests.wants_keyboard = main.wants_keyboard;
            state.requests.pastes.clone_from(&main.pastes);
            state.requests.clipboard_keys = main.clipboard_keys;
            state.requests.caret = main.caret;
        }
        // The program's, taken ahead of whatever has the keyboard, whichever view that is.
        state
            .requests
            .intercepted_keys
            .clone_from(&main.intercepted_keys);
        state.requests.masked = main.masked;
        state.requests.keyboard_toggles = self.toggles.get(&id).copied().unwrap_or(0);
        state.scaled(ratio.recip()).requests
    }

    fn describe(
        &mut self,
        id: ViewRef,
        region: &ShownView,
        describe: u64,
        ratio: f32,
    ) -> Option<Description> {
        let window = self.windows.get(&id).copied()?;
        let output = self.runner.output()?;
        let tree = output.window_accessibility_tree(window, "", region.rect.size() * ratio);
        self.changed_nodes(id, describe, placed(tree, ratio))
    }

    /// `tree`, an update of the view's accessibility tree, less what the host holds of it
    /// (`SentTree::describe`), starting over when `describe` says the host holds none.
    fn changed_nodes(
        &mut self,
        id: ViewRef,
        describe: u64,
        tree: TreeUpdate,
    ) -> Option<Description> {
        let held = self.sent_nodes.entry(id).or_default();
        if held.0 != describe {
            *held = (describe, be_sdk_api::SentTree::default());
        }
        held.1.describe(tree)
    }

    fn follow_actions(&mut self, regions: &[ShownView]) {
        // A view the host stops showing forgets its actions, so it sends them again when it
        // is shown again.
        self.sent_actions
            .retain(|view, _| regions.iter().any(|region| region.id() == *view));
        // And its accessibility tree, which it sends whole again. An anchored view is framed by
        // itself (`anchored_frame`), so it is shown for as long as its owner holds it.
        let mut sent = std::mem::take(&mut self.sent_nodes);
        sent.retain(|view, _| {
            regions.iter().any(|region| region.id() == *view) || self.owner_of(*view).is_some()
        });
        self.sent_nodes = sent;
        let context = self.runner.context();
        let version = context.actions().version();
        if version != self.actions_version {
            self.actions = context.actions().every_document_action();
            self.actions_version = version;
        }
    }

    /// The view's actions when they changed since it last sent them: those registered in its
    /// window, and for the main view every other its editor registered. The group with no window
    /// names each action of the app once, whichever view it is of, so where the view has one of
    /// that name it is the view's (two canvases each have an Undo), and one only another
    /// editor's views have is left out.
    fn changed_actions(&mut self, id: ViewRef) -> Option<Vec<be_sdk::Action>> {
        let window = self.windows.get(&id).copied();
        let changed = (self.actions_version, window);
        if self
            .sent_actions
            .get(&id)
            .is_some_and(|(seen, _)| *seen == changed)
        {
            return None;
        }
        let main = id.view.is_main();
        let instances: HashMap<_, _> = self
            .windows
            .iter()
            .map(|(view, window)| (*window, view.instance))
            .collect();
        // Of each name, the one nearest the view and, of several there (a "Move" for each tab),
        // the one where the focus is.
        let mut nearest = HashMap::default();
        for group in &self.actions {
            let Some(at) = group.window else { continue };
            let from = match instances.get(&at) {
                _ if Some(at) == window => Of::View,
                Some(instance) if *instance == id.instance => Of::Editor,
                None => Of::Elsewhere,
                Some(_) => Of::AnotherEditor,
            };
            for action in &group.actions {
                let found = (from, !action.live);
                let held = nearest.entry(action.id.as_str()).or_insert((found, action));
                if found < held.0 {
                    *held = (found, action);
                }
            }
        }
        // First in the order of the group with no window, where what answers innermost to the
        // focus comes first.
        let of_app = self
            .actions
            .iter()
            .filter(|group| main && group.window.is_none());
        let of_view = self
            .actions
            .iter()
            .filter(|group| window.is_some() && group.window == window);
        let mut listed = HashSet::default();
        let mut actions: Vec<be_sdk::Action> = Vec::new();
        for action in of_app.chain(of_view).flat_map(|group| &group.actions) {
            let action = match nearest.get(action.id.as_str()) {
                Some(((Of::AnotherEditor, _), _)) => continue,
                Some((_, action)) => *action,
                None => action,
            };
            if !listed.insert(action.id.as_str()) {
                continue;
            }
            actions.push(be_sdk::Action {
                id: action.id.clone(),
                label: action.label.clone(),
                glyph: action.glyph.clone().unwrap_or_default(),
                shortcut: action.shortcut,
                enabled: action.enabled,
                why: action.why.clone(),
                checked: action.checked,
                marked: action.marked,
                live: action.live,
            });
        }
        let sent = self
            .sent_actions
            .insert(id, (changed, actions.clone()))
            .map(|(_, sent)| sent);
        (sent.as_ref() != Some(&actions)).then_some(actions)
    }

    fn region_frame(
        &mut self,
        surfaces: &mut Surfaces<Painter>,
        region: &ShownView,
        keyboard: Option<ViewRef>,
    ) -> Frame {
        let ratio = self.ratio;
        let id = region.id();
        let window = self.windows.get(&id).copied();
        let output = self.runner.output();
        let report = self.views.take_report(id);
        let overlays: Vec<Rect> = report
            .floating_painted
            .iter()
            .filter(|rect| !report.marks_painted.contains(rect))
            .copied()
            .collect();
        let mut backdrop = None;
        if let Some(output) = window.and_then(|window| output?.window(window)) {
            let surface = surfaces.of(id);
            let by = surface.visible * ratio;
            note(surface, output, by, &overlays);
            backdrop = opaque(output.window.appearance.clear_color.into());
        }
        let held = self.escaped.entry(id).or_default();
        match window {
            Some(window) => escaped::follow(
                held,
                output.map_or(&[][..], |output| output.escaped.as_slice()),
                window,
            ),
            None => held.clear(),
        }
        let anchored = escaped::report(held, region.view.id, ratio);
        // From the corner of what is drawn of it.
        let effects: Vec<EffectSlab> = (report.effects.into_iter())
            .map(|slab| slab.scaled(ratio.recip()).translated(-region.visible))
            .collect();
        let told = self.effects.entry(id).or_default();
        if *told != effects {
            told.clone_from(&effects);
            // They go with a painting, though nothing it paints may have changed.
            surfaces.of(id).damage(Damage::Region(Region::NOTHING));
        }
        let to_region = |rect: Rect| rect.scaled(ratio.recip());
        let fitted = report
            .fitted
            .filter(|_| region.fit)
            .map(|fitted| fitted / ratio);
        if let Some(fitted) = fitted {
            surfaces.of(id).size = be_sdk::fitted_pixels(fitted, region.raster);
        }
        Frame {
            content: report.content.map(to_region),
            painted: report.painted.into_iter().map(to_region).collect(),
            floating: report.floating.into_iter().map(to_region).collect(),
            floating_painted: report.floating_painted.into_iter().map(to_region).collect(),
            marks: report.marks.into_iter().map(to_region).collect(),
            marks_painted: report.marks_painted.into_iter().map(to_region).collect(),
            claims: report
                .claims
                .into_iter()
                .map(|claim| PressClaim {
                    rect: to_region(claim.rect),
                    ..claim
                })
                .collect(),
            keeps_focus: report.keeps_focus.into_iter().map(to_region).collect(),
            kept_clear: report.kept_clear.into_iter().map(to_region).collect(),
            window: self.requests(id, keyboard, ratio),
            description: match region.describe {
                Some(describe) => self.describe(id, region, describe, ratio),
                // Described again later, it sends its whole tree.
                None => {
                    self.sent_nodes.remove(&id);
                    None
                }
            },
            actions: self.changed_actions(id),
            anchored,
            fitted,
            backdrop,
            loading: report.loading,
            failed: report.failed,
            empty: report.empty,
            effects,
            ..Frame::default()
        }
    }

    fn owner_of(&self, view: ViewRef) -> Option<ViewRef> {
        self.escaped
            .iter()
            .find(|(owner, held)| {
                owner.instance == view.instance
                    && held
                        .iter()
                        .any(|shown| anchored_view(shown.escaped.layer.id) == view.view)
            })
            .map(|(owner, _)| *owner)
    }

    fn anchored_shown(&mut self, view: ViewRef) -> Option<&mut escaped::Shown> {
        self.escaped
            .iter_mut()
            .filter(|(owner, _)| owner.instance == view.instance)
            .flat_map(|(_, held)| held.iter_mut())
            .find(|shown| anchored_view(shown.escaped.layer.id) == view.view)
    }

    fn anchored_frame(&mut self, region: &ShownView) -> Frame {
        let output = self.runner.output();
        let context = self.runner.context();
        let mut description = None;
        if let Some(describe) = region.describe
            && let Some(owner) = self.owner_of(region.id())
            && let Some(window) = self.windows.get(&owner).copied()
            && let Some(space) = context.windows().layer_space(window)
            && let Some(output) = output
            && let Some(shown) = self.escaped.get(&owner).and_then(|held| {
                held.iter()
                    .find(|shown| anchored_view(shown.escaped.layer.id) == region.view.id)
            })
        {
            let layer = &shown.escaped.layer;
            let tree = output.escaped_accessibility_tree(
                layer.id,
                layer.rect.size(),
                layer.rect.min,
                space.to_host,
            );
            description = tree.and_then(|tree| self.changed_nodes(region.id(), describe, tree));
        }
        if region.describe.is_none() {
            self.sent_nodes.remove(&region.id());
        }
        match self.anchored_shown(region.id()) {
            Some(shown) => escaped::framed(shown, description),
            None => Frame::default(),
        }
    }

    fn stopped(&self) -> Option<Stopped> {
        self.runner.exited().then(|| match self.runner.failure() {
            Some(failure) => Stopped::Failed(failure.to_owned()),
            None => Stopped::Closed,
        })
    }
}

fn placed(mut tree: TreeUpdate, ratio: f32) -> TreeUpdate {
    let root = tree
        .tree
        .as_ref()
        .map_or(beui_core::accessibility::WINDOW_NODE, |tree| tree.root);
    for (id, node) in &mut tree.nodes {
        if *id == root {
            node.set_transform(Affine::scale(f64::from(ratio.recip())));
        }
    }
    tree
}

impl ModuleRunner {
    fn tell_keyboard(&self) {
        let mut keyboard: Vec<ViewRef> = self.focused.iter().copied().collect();
        keyboard.sort_by_key(|view| (view.instance.0, view.view.0));
        self.views.set_keyboard(keyboard);
    }
}

impl Regions for ModuleRunner {
    type Painter = Painter;

    fn input(&mut self, region: &ShownView, event: &TimedInput, over: Option<(ViewRef, Pos2)>) {
        let id = region.id();
        let window = self.windows.get(&id).copied();
        if let Input::Focus(focused) = event.input {
            if let Some(window) = window {
                self.send(Incoming::Window(WindowReport::Focused { window, focused }));
            }
            let was = !self.focused.is_empty();
            match (focused, window) {
                (true, Some(window)) => {
                    self.focus_told.insert(id, window);
                }
                (false, None) => {
                    if let Some(told) = self.focus_told.remove(&id) {
                        self.send(Incoming::Window(WindowReport::Focused {
                            window: told,
                            focused: false,
                        }));
                    }
                }
                _ => {
                    self.focus_told.remove(&id);
                }
            }
            match focused {
                true => self.focused.insert(id),
                false => self.focused.remove(&id),
            };
            let now = !self.focused.is_empty();
            if was != now {
                self.send(Incoming::logical(Input::Focus(now)).at(input::time(event)));
            }
            self.tell_keyboard();
        } else {
            let incoming = match anchored_layer(id.view).zip(region.anchor_space) {
                Some((layer, space)) => {
                    let input = escaped::to_host(event.input.clone(), space.to_host);
                    Incoming::layer(layer, input).at(input::time(event))
                }
                None => input::translate(event),
            };
            let over = over.and_then(|(view, pos)| match anchored_layer(view.view) {
                Some(layer) => {
                    let space = self.spaces.get(&view)?;
                    Some(Over::Layer(layer, space.to_host.point(pos)))
                }
                None => Some(Over::View(view, pos)),
            });
            let target = match over {
                Some(Over::View(view, _)) => Some(view),
                _ => Some(id).filter(|id| anchored_layer(id.view).is_none()),
            };
            let unframed = target.is_some_and(|target| {
                !self.windows.contains_key(&target) && !self.listed.contains(&target)
            });
            match unframed || !self.held.is_empty() {
                true => self.held.push(Held::View {
                    region: id,
                    over,
                    incoming,
                }),
                false => {
                    self.push_for(id, over, incoming);
                }
            }
        }
    }

    fn dismiss_anchored(&mut self, _region: &ShownView, views: &[ViewId]) {
        for layer in views.iter().copied().filter_map(anchored_layer) {
            self.runner.context().windows().dismiss_layer(layer);
        }
    }

    fn run_action(&mut self, region: &ShownView, id: &str) {
        let context = self.runner.context();
        match self.windows.get(&region.id()) {
            Some(window) => context.actions().request_in(*window, id.to_owned()),
            None => context.actions().request(id.to_owned()),
        }
    }

    fn node_action(&mut self, _region: &ShownView, request: ActionRequest) {
        self.runner.accessibility_action(request);
    }

    fn owner(&self, view: ViewRef) -> Option<ViewRef> {
        self.owner_of(view)
    }

    fn frame(
        &mut self,
        used: Option<Editor>,
        active: Option<ViewRef>,
        regions: &[ShownView],
    ) -> Result<Ran, Option<Stopped>> {
        let reports = &self.runner.windows()[0].reports;
        reports.system_preferences(be_sdk::host_preferences().into());
        reports.utc_offset(be_sdk::host_utc_offset());
        let ratio = self.ratio(regions);
        self.ratio = ratio;
        let hosting = match regions.iter().any(|region| region.windows) {
            true => WindowHosting::Any,
            false => WindowHosting::Placed,
        };
        if self.runner.context().windows().window_hosting() != hosting {
            self.runner.context().windows().set_window_hosting(hosting);
        }
        let context = self.runner.context().clone();
        context.prepare(|| self.show(regions, ratio));
        self.runner
            .set_occluded(regions.iter().all(|region| region.hidden));
        if let Some(now) = be_sdk::frame_time() {
            self.runner.context().clock().set(now);
            beui_core::timer::pin_wall_clock(Some((now, be_sdk::wall_clock())));
        }
        self.describe_views(regions);
        let Some(frame) = self
            .runner
            .frame(&mut HostPlatform(used), SafeArea::default())
        else {
            return Err(self.stopped());
        };
        self.match_windows(ratio, regions, active);
        self.tell_focus();
        let released = self.release_held();
        debug_assert!(
            regions
                .iter()
                .filter(|region| region.view.is_main())
                .all(|region| self.windows.contains_key(&region.id())),
            "every main view the app frames has a window to hear its input"
        );
        self.follow_actions(regions);
        self.count_toggles(regions, active);
        Ok(Ran {
            keyboard: self.keyboard_view(),
            asks: std::mem::take(&mut self.asks),
            repaint_after: match released {
                true => Some(std::time::Duration::ZERO),
                false => frame.wait(),
            },
            animating: frame.animating,
            // Input released after the runner's frame, or that the frame left to those after it, is
            // taken in by the next one.
            input_waiting: released || self.runner.has_events(),
        })
    }

    fn opened(&mut self, regions: &[ShownView]) {
        for region in regions.iter().filter(|region| !region.view.is_anchored()) {
            let id = region.id();
            let Some(window) = self
                .floated
                .iter()
                .find(|(_, floated)| floated.region == id)
                .map(|(window, _)| *window)
            else {
                continue;
            };
            if let Some(floated) = self.floated.get_mut(&window) {
                floated.shown = true;
            }
            self.windows.insert(id, window);
            self.placements.insert(id, region.view.placement);
        }
        self.views.set_floated(
            self.floated
                .iter()
                .filter(|(_, floated)| floated.shown)
                .map(|(window, floated)| (floated.region, *window))
                .collect(),
        );
    }

    fn framed(
        &mut self,
        surfaces: &mut Surfaces<Painter>,
        region: &ShownView,
        keyboard: Option<ViewRef>,
    ) -> Frame {
        self.region_frame(surfaces, region, keyboard)
    }

    fn anchored_frame(&mut self, region: &ShownView) -> Frame {
        ModuleRunner::anchored_frame(self, region)
    }

    fn anchored(&mut self, view: ViewRef) -> Option<&mut Surface<Painter>> {
        self.anchored_shown(view).map(|shown| &mut shown.surface)
    }

    fn painting(
        &mut self,
        surfaces: &Surfaces<Painter>,
        region: ViewRef,
    ) -> Option<beui_core::painting::Painting> {
        if let Some(shown) = self.anchored_shown(region) {
            let output = &shown.escaped.output;
            return beui_core::painting::painting(
                output,
                output.size,
                output.pixels_per_point,
                beui_types::Color32::TRANSPARENT,
                beui_core::painting::Punches::Erase,
            )
            .ok();
        }
        let surface = surfaces.get(region)?;
        let output = surface.painter.output()?;
        let (width, height) = surface.size;
        let pixels_per_point = output.pixels_per_point;
        let size = match self.placements.get(&region) {
            Some(ViewPlacement::Host(HostView::Window)) => output.size,
            _ => vec2(
                width as f32 / pixels_per_point,
                height as f32 / pixels_per_point,
            ),
        };
        beui_core::painting::painting(
            output,
            size,
            pixels_per_point,
            output.window.appearance.clear_color.into(),
            beui_core::painting::Punches::Erase,
        )
        .ok()
    }

    fn overflows(&mut self, region: ViewRef) -> Vec<String> {
        let Some(window) = self.windows.get(&region) else {
            return Vec::new();
        };
        // Asked only for the host's paintings (be-sdk's `Screens::paintings`), so computed now
        // rather than every frame while the app is described.
        self.runner
            .program()
            .overflows()
            .into_iter()
            .filter(|(held, _)| held == window)
            .map(|(_, found)| found)
            .collect()
    }

    #[cfg(target_arch = "wasm32")]
    fn paint(
        painter: &mut Painter,
        gpu: &SurfaceGpu,
        target: &PaintTarget<'_>,
        size: (u32, u32),
        repaint: Damage,
    ) -> Option<Vec<SurfaceRect>> {
        surface::paint(painter, gpu, target, size, repaint)
    }
}

/// Whose an action is, as a view of an editor sees it (`changed_actions`), nearest first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Of {
    View,
    Editor,
    /// A window that is no view's.
    Elsewhere,
    AnotherEditor,
}

#[cfg(test)]
mod tests;

/// A view cleared to an opaque color is backed by it on the host (`FrameReport::backdrop`).
fn opaque(clear: beui_types::Color32) -> Option<be_sdk_api::accessibility::Color> {
    let [red, green, blue, alpha] = clear.to_array();
    (alpha == u8::MAX).then_some(be_sdk_api::accessibility::Color {
        red,
        green,
        blue,
        alpha,
    })
}
