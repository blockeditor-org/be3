//! Space itself, built for the apps' platform alone.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use be_lib_geometry::{Pos2, Vec2, pos2, vec2};
use be_lib_layers::{Area, LayerId, LayerList, WindowLayers};
use be_lib_ui_types::{
    CursorIcon, Fonts,
    input::Timed,
    window::{WindowId, WindowReport, WindowRequest},
};
use be_lib_window_system::{app::Setup, window::WindowState};
use be_sdk_root::OwnSurface;
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::guest::{Executor, LocalFuture, spawn};
use be_wasm_root_api::{
    AskedOfWindow, Fit, FrameDone, FrameRequest, Pictures, PlacedWindow, WindowSize,
    compositor::guest as compositor,
    frames,
    host::guest as host,
    input::{self, FileDrag},
    paintings,
};
use beui_core::{context::Context, frame_output::WindowOutput};
use beui_font_skrifa::{FontBytes, FontData, FontLibrary, FontSources, SkrifaFonts};
use beui_layer_space::{Space, ViewTarget};
use beui_renderer_wgpu::present::GpuSetup;
use beui_runner::{Incoming, Layer, LayerView, Units};
use beui_types::PreferenceSource;

/// The one surface it draws, which fills its window.
const SURFACE: u32 = 0;
const LAYER: LayerId = LayerId(0);

/// Values as an app's screens hold them: sRGB-encoded, in a plain format.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[derive(Clone)]
struct Root(Rc<State>);

struct State {
    waker: Waker,
    space: RefCell<Space>,
    surface: RefCell<OwnSurface>,
    /// What it draws with, once its first frame asked its host whether it draws.
    gpu: RefCell<Option<(wgpu::Device, wgpu::Queue)>>,
    /// Whose fonts and preferences what Space draws of its own is in, once it has started.
    context: RefCell<Option<Context>>,
    /// The instant its host's frame clock's zero is at.
    epoch: Instant,
    /// What came in since the last frame, for Space to point its panels with.
    incoming: RefCell<Vec<Incoming>>,
    /// What files dragged over its window did since the last frame, in order.
    drags: RefCell<Vec<FileDrag>>,
    /// The compositor's window that files are over, which was told so.
    files_over: Cell<Option<WindowId>>,
    /// Whether files are over its window, on a panel or not.
    dragging: Cell<bool>,
    /// The compositor's windows, its first always the first.
    windows: RefCell<Vec<Window>>,
    /// What the compositor asked of its windows since the last frame.
    requests: RefCell<Vec<WindowRequest>>,
    /// What happened to them that the compositor is yet to be told.
    reports: RefCell<Vec<WindowReport>>,
    /// What the compositor was last told of them.
    told: RefCell<Vec<PlacedWindow>>,
}

/// One of the compositor's windows.
struct Window {
    output: WindowOutput,
    image: Option<u64>,
    drawn: u64,
    /// The image, which Space is handed at its next frame.
    texture: Option<Option<wgpu::Texture>>,
}

impl Window {
    fn new(id: WindowId, size: Vec2) -> Self {
        Self {
            output: WindowOutput {
                id,
                size,
                layers: Rc::default(),
                window: WindowState::default(),
                changed: true,
                damage: Default::default(),
                moved: None,
                pixels_per_point: 1.0,
            },
            image: None,
            drawn: 0,
            texture: None,
        }
    }
}

fn raw(window: WindowId) -> Option<u64> {
    (!window.is_main()).then(|| window.raw())
}

fn window_of(raw: Option<u64>) -> WindowId {
    raw.map_or(WindowId::MAIN, WindowId::from_raw)
}

impl Root {
    fn new(waker: Waker) -> Self {
        Self(Rc::new(State {
            waker,
            space: RefCell::new(Space::new()),
            surface: RefCell::new(OwnSurface::new(SURFACE, (1, 1))),
            gpu: RefCell::default(),
            context: RefCell::default(),
            epoch: Instant::now(),
            incoming: RefCell::default(),
            drags: RefCell::default(),
            files_over: Cell::default(),
            dragging: Cell::default(),
            windows: RefCell::new(vec![Window::new(WindowId::MAIN, vec2(1.0, 1.0))]),
            requests: RefCell::default(),
            reports: RefCell::default(),
            told: RefCell::default(),
        }))
    }

    /// Sets Space up with its host's device and fonts, and starts hearing the compositor.
    async fn start(&self) -> Result<(), String> {
        if self.0.context.borrow().is_some() {
            return Ok(());
        }
        let waker = self.0.waker.clone();
        let mut setup = Setup::new(be_lib_window_system::app::Waker::new(move || waker.wake()));
        if host::draws().await.unwrap_or(true) {
            let (device, queue) = be_wasm_gpu_guest::request_device(&wgpu::DeviceDescriptor {
                label: Some("space device"),
                required_limits: be_wasm_gpu_guest::limits(),
                ..Default::default()
            })?;
            setup.provide(GpuSetup {
                lost: beui_renderer_wgpu::watch_loss(&device),
                device: device.clone(),
                queue: queue.clone(),
                format: FORMAT,
            });
            *self.0.gpu.borrow_mut() = Some((device, queue));
        }
        let fonts = host::fonts()
            .await
            .map_err(|error| format!("the host gave no fonts: {error:?}"))?;
        let fonts: Fonts = be_wasm_ops::decode(&fonts).ok_or("the host's fonts cannot be read")?;
        let fonts = FontSources::of_faces(fonts.faces.into_iter().map(|face| {
            let data = FontData::new(FontBytes::Shared(Arc::from(face.data)), face.index);
            (face.role, data)
        }));
        let context = Context::new(SkrifaFonts::new(FontLibrary::new(fonts)));
        setup.provide(context.clone());
        self.0.space.borrow_mut().setup(&setup);
        *self.0.context.borrow_mut() = Some(context);
        spawn(self.clone().hear_pictures());
        Ok(())
    }

    /// Follows the person's preferences.
    fn prefer(&self, device: be_lib_ui_types::HostDevice) {
        let preferences = be_sdk_root::settings::preferences(device);
        if let Some(context) = &*self.0.context.borrow() {
            context
                .preferences()
                .set_layer(PreferenceSource::System, preferences.into());
        }
    }

    /// Hears each change of the compositor's pictures, for its life.
    async fn hear_pictures(self) {
        let mut seen = 0;
        while let Ok(pictures) = compositor::pictures(seen).await {
            seen = pictures.generation;
            self.pictured(pictures);
            self.0.waker.wake();
        }
    }

    fn pictured(&self, pictures: Pictures) {
        let mut windows = self.0.windows.borrow_mut();
        for requests in &pictures.requests {
            let requests = WindowRequest::decode_all(requests)
                .expect("the host hands on the compositor's window requests");
            for request in requests {
                let id = request.window();
                let open = windows.iter().any(|window| window.output.id == id);
                match &request {
                    WindowRequest::Open { size, .. } if !open => {
                        windows.push(Window::new(id, *size));
                    }
                    // A second by one's id, as one by its first's, is closed again.
                    WindowRequest::Open { .. } => {
                        self.0.reports.borrow_mut().push(WindowReport::Closed(id));
                        continue;
                    }
                    WindowRequest::Close(_) if !id.is_main() => {
                        windows.retain(|window| window.output.id != id);
                        self.0.reports.borrow_mut().push(WindowReport::Closed(id));
                    }
                    _ => {}
                }
                self.0.requests.borrow_mut().push(request);
            }
        }
        for window in windows.iter_mut() {
            let picture = pictures
                .windows
                .iter()
                .find(|picture| window_of(picture.window) == window.output.id);
            let (image, drawn) =
                picture.map_or((None, 0), |picture| (picture.image, picture.drawn));
            if window.image != image {
                window.image = image;
                window.texture = Some(image.and_then(be_wasm_gpu_guest::import_texture));
                window.output.changed = true;
            }
            window.output.changed |= window.drawn != drawn;
            window.drawn = drawn;
            let requests = &mut window.output.window.requests;
            requests.cursor = picture
                .and_then(|picture| CursorIcon::from_name(&picture.cursor))
                .unwrap_or_default();
            requests.pointer_locked = picture.is_some_and(|picture| picture.pointer_locked);
            requests.every_sample = picture.is_some_and(|picture| picture.every_sample);
        }
    }

    /// Takes what Space made of the input that came in: the compositor's windows' input, handed
    /// on, and what became of the windows.
    fn hand_on(&self, incoming: Vec<Incoming>) -> Vec<Delivered> {
        let mut windows = self.0.windows.borrow_mut();
        let mut delivered: Vec<Delivered> = Vec::new();
        for incoming in incoming {
            match incoming {
                Incoming::Input {
                    window, input, at, ..
                } => {
                    let Some(to) = windows.iter().find(|to| to.output.id == window) else {
                        continue;
                    };
                    let scale = to.output.pixels_per_point;
                    let event = Timed {
                        input: input.scaled(scale),
                        time: at.map(|at| {
                            u64::try_from(at.saturating_duration_since(self.0.epoch).as_nanos())
                                .unwrap_or(u64::MAX)
                        }),
                    };
                    match delivered.last_mut() {
                        Some(last) if (last.window, last.scale) == (window, scale) => {
                            last.events.push(event);
                        }
                        _ => delivered.push(Delivered {
                            window,
                            scale,
                            events: vec![event],
                        }),
                    }
                }
                Incoming::Window(report) => {
                    let id = report.window();
                    match &report {
                        WindowReport::Closed(_) => {
                            windows.retain(|window| window.output.id != id);
                            self.0.requests.borrow_mut().push(WindowRequest::Close(id));
                        }
                        WindowReport::Resized { size, .. } => {
                            if let Some(window) = windows.iter_mut().find(|to| to.output.id == id) {
                                window.output.size = *size;
                            }
                        }
                        WindowReport::Scaled {
                            pixels_per_point, ..
                        }
                        | WindowReport::Rastered {
                            pixels_per_point, ..
                        } => {
                            if let Some(window) = windows.iter_mut().find(|to| to.output.id == id) {
                                window.output.pixels_per_point = *pixels_per_point;
                            }
                        }
                        WindowReport::Placed { .. }
                        | WindowReport::Moved { .. }
                        | WindowReport::Covered { .. }
                        | WindowReport::Focused { .. } => {}
                    }
                    self.0.reports.borrow_mut().push(report);
                }
                Incoming::Layer { .. }
                | Incoming::FileDrag { .. }
                | Incoming::Controller(_)
                | Incoming::Opened(_) => {}
            }
        }
        delivered
    }

    /// What the compositor's windows are now.
    fn placed(&self, space: &Space) -> Vec<PlacedWindow> {
        self.0
            .windows
            .borrow()
            .iter()
            .map(|window| {
                let WindowOutput {
                    id,
                    size,
                    pixels_per_point,
                    ..
                } = window.output;
                PlacedWindow {
                    window: raw(id),
                    size: WindowSize {
                        width: size.x,
                        height: size.y,
                        pixels_per_point,
                    },
                    focused: space.focused() == Some(id),
                    fit: fit(space, id, size),
                }
            })
            .collect()
    }

    /// Hands the compositor the files dragged over its window as they move over the panels: the
    /// window they are `over` now hears them, the one they left hears them leave, and files
    /// dropped on none are let go of.
    fn carry_files(&self, over: Option<WindowId>) {
        for drag in self.0.drags.take() {
            self.0.dragging.set(matches!(drag, FileDrag::Hovered));
            if let FileDrag::Dropped(files) = drag {
                self.files_over(over);
                match self.0.files_over.take() {
                    Some(window) => drag_files(window, FileDrag::Dropped(files)),
                    None => spawn(async move {
                        for file in files {
                            let _ = host::let_go_dropped(file.id).await;
                        }
                    }),
                }
            }
        }
        self.files_over(over.filter(|_| self.0.dragging.get()));
    }

    fn files_over(&self, over: Option<WindowId>) {
        let left = self.0.files_over.replace(over);
        if left == over {
            return;
        }
        if let Some(left) = left {
            drag_files(left, FileDrag::Cancelled);
        }
        if let Some(over) = over {
            drag_files(over, FileDrag::Hovered);
        }
    }

    /// Tells the compositor what became of its windows and what they heard, waiting for nothing.
    fn tell(&self, placed: Vec<PlacedWindow>, delivered: Vec<Delivered>) {
        let reports = self.0.reports.take();
        let mut told = self.0.told.borrow_mut();
        if *told != placed || !reports.is_empty() {
            told.clone_from(&placed);
            let said = compositor::set_windows(placed, WindowReport::encode_all(&reports));
            // A host that cannot hear it has stopped, which it says itself.
            spawn(async move {
                let _ = said.await;
            });
        }
        for Delivered {
            window,
            scale,
            events,
        } in delivered
        {
            let events = be_lib_ui_types::input::encode(&events);
            let said = compositor::deliver(raw(window), scale, events);
            spawn(async move {
                let _ = said.await;
            });
        }
    }

    fn draw(&self, space: &mut Space, windows: &[WindowOutput]) -> Result<(), String> {
        let gpu = self.0.gpu.borrow();
        let Some((device, queue)) = &*gpu else {
            return Ok(());
        };
        let surface = self.0.surface.borrow();
        let texture = be_wasm_gpu_guest::texture(surface.acquire()?)?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        space.draw(
            &mut encoder,
            windows,
            &[ViewTarget {
                view: 0,
                texture: &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                format: FORMAT,
            }],
            &[],
        );
        queue.submit([encoder.finish()]);
        surface.present(None);
        Ok(())
    }

    async fn frame(&self, request: FrameRequest) -> Result<FrameDone, String> {
        self.start().await?;
        self.prefer(request.device);
        let WindowSize {
            width,
            height,
            pixels_per_point,
        } = request.windows[0].size;
        let platform = vec2(
            (width * pixels_per_point).round().max(1.0),
            (height * pixels_per_point).round().max(1.0),
        );
        let size = (platform.x as u32, platform.y as u32);
        let time = Duration::from_nanos(request.time);
        let view = LayerView {
            platform,
            pixels_per_point,
            now: self.0.epoch + time,
        };
        let mut space = self.0.space.borrow_mut();
        let mut incoming = self.0.incoming.take();
        space.input(&mut incoming, &view);
        let delivered = self.hand_on(incoming);
        let mut windows = Vec::new();
        for window in self.0.windows.borrow_mut().iter_mut() {
            if let Some(texture) = window.texture.take() {
                space.picture(window.output.id, texture);
            }
            windows.push(window.output.clone());
            window.output.changed = false;
        }
        let requests = self.0.requests.take();
        let composed = space.compose(&windows, &requests, &view);
        self.tell(self.placed(&space), delivered);
        self.carry_files(space.mouse.hovered);
        let resized = self.0.surface.borrow().size() != size;
        if resized {
            self.0.surface.borrow_mut().resize(size);
        }
        if resized || composed.window.changed {
            self.draw(&mut space, &windows)?;
        }
        let asks = composed.window.window.requests;
        let mut layer = self
            .0
            .surface
            .borrow()
            .layer(LAYER, Pos2::ZERO, pixels_per_point);
        layer.input.hit = Area::default();
        let next = match composed.repaint_after {
            Duration::MAX => None,
            after => u64::try_from((time + after).as_nanos()).ok(),
        };
        Ok(FrameDone {
            layers: Some(
                LayerList {
                    windows: vec![WindowLayers {
                        window: None,
                        layers: vec![layer],
                    }],
                }
                .encode(),
            ),
            next,
            owes: Vec::new(),
            windows: vec![AskedOfWindow {
                cursor: asks.cursor.name().to_owned(),
                pointer_locked: asks.pointer_locked,
                every_sample: windows
                    .iter()
                    .any(|window| window.window.requests.every_sample),
                ..AskedOfWindow::nothing(None)
            }],
            host_input: Vec::new(),
            apps_in_use: None,
            window_requests: Vec::new(),
            locked: false,
            shows: be_wasm_root_api::Shows::Opened,
            unsaved: false,
            went_without: false,
            rounds: 0,
        })
    }
}

fn drag_files(window: WindowId, drag: FileDrag) {
    let said = compositor::drag_files(raw(window), drag);
    spawn(async move {
        let _ = said.await;
    });
}

/// Input for one of the compositor's windows, in its pixels.
struct Delivered {
    window: WindowId,
    scale: f32,
    events: Vec<Timed>,
}

/// Where the panel of `window`, `size` points, shows in Space's own window, as nearly as a map of
/// its corners says it.
fn fit(space: &Space, window: WindowId, size: Vec2) -> Option<Fit> {
    let corner = |at: Pos2| space.down(window, at).map(|(_, at)| at);
    let origin = corner(Pos2::ZERO)?;
    let across = corner(pos2(size.x, 0.0))? - origin;
    let down = corner(pos2(0.0, size.y))? - origin;
    Some(Fit {
        xx: across.x / size.x,
        xy: across.y / size.x,
        yx: down.x / size.y,
        yy: down.y / size.y,
        dx: origin.x,
        dy: origin.y,
    })
}

impl frames::exports::Guest for Root {
    fn frame(&self, request: FrameRequest) -> LocalFuture<FrameDone> {
        let root = self.clone();
        Box::pin(async move {
            root.frame(request)
                .await
                .expect("its host gives it fonts and a device to draw on")
        })
    }
}

impl input::exports::Guest for Root {
    fn deliver(&self, _window: Option<u64>, _scale: f32, events: Vec<u8>) -> LocalFuture<()> {
        let events = be_lib_ui_types::input::decode(&events).expect("its host hands it input");
        self.0
            .incoming
            .borrow_mut()
            .extend(events.into_iter().map(|Timed { input, time }| {
                Incoming::new(Units::Physical, input)
                    .at(time.map(|time| self.0.epoch + Duration::from_nanos(time)))
            }));
        Box::pin(async {})
    }

    fn act(&self, _window: Option<u64>, _request: Vec<u8>) -> LocalFuture<()> {
        // It describes nothing of its own, so nothing is asked of it.
        Box::pin(async {})
    }

    /// Files dragged go to the window under the cursor, if any, as its next frame finds it
    /// (`carry_files`).
    fn drag_files(&self, _window: Option<u64>, drag: FileDrag) -> LocalFuture<()> {
        self.0.drags.borrow_mut().push(drag);
        self.0.waker.wake();
        Box::pin(async {})
    }
}

impl paintings::exports::Guest for Root {
    fn paintings(&self) -> LocalFuture<Vec<u8>> {
        let windows: Vec<WindowOutput> = self
            .0
            .windows
            .borrow()
            .iter()
            .map(|window| window.output.clone())
            .collect();
        let painting = self.0.space.borrow_mut().painting(&windows);
        let painted = beui_paint_format::ScreenPaintings {
            screens: painting
                .into_iter()
                .map(|painting| (u64::from(SURFACE), painting))
                .collect(),
            overflows: Vec::new(),
        };
        Box::pin(async move { painted.encode() })
    }

    fn hit(&self, _window: Option<u64>, _x: f32, _y: f32) -> LocalFuture<Option<u64>> {
        Box::pin(async { Some(LAYER.0) })
    }

    fn window(&self) -> LocalFuture<Option<paintings::WholeWindow>> {
        Box::pin(async { None })
    }
}

pub struct Shown {
    executor: Executor,
}

impl Guest for Shown {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        Ok(Self {
            executor: be_wasm_root_api::executor(Root::new(waker), |_, _, _| None),
        })
    }

    fn step(&mut self, inbound: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<Flow, String> {
        be_wasm_gpu_guest::poll();
        self.executor.step(inbound, outbound)?;
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(Shown);
