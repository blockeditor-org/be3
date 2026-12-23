//! Another root over be-root, which shows its windows in space (be-space, under
//! `BEUI_LAYERS=space`; projects/be3/guides/beui/space.md): the host's window is that root's, and
//! be-root's windows, the compositor's, are drawn into a picture each, which that root is given
//! by `be3:root/compositor` with what be-root asks of them. It says what the windows are to be
//! and hands them their input, which the compositor hears with its next frame.
//!
//! The host steps the compositor at its own pace (`RootShell::step_compositor`): the root over it
//! draws every host frame from the latest pictures, however long an app takes. With the clock
//! stopped the compositor's frame is drawn whole before it, so what a host frame shows does not
//! depend on how fast the machine is. Both step on the host's frame thread, so either holds the
//! other up while it runs, and one that traps ends be-host.
//!
//! A picture is emptied as it is withdrawn, and as the session locks all are (`Over::conceal`):
//! a root that goes on drawing one it was given draws nothing, and is given no other until
//! be-root draws its lock screen. What a root copied out of a picture into a texture of its own
//! is out of the host's reach: the host forgets the surfaces it showed until then, but not what
//! the root presents next.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use be_lib_layers::{Affine, Layer, LayerList};
use be_lib_ui_types::window::{WindowId, WindowReport, WindowRequest};
use be_wasm_root_api::{AskedOfWindow, FrameRequest, Picture, PlacedWindow, ShownWindow};
use be_wasm_root_host::{Asked, Polled, Root};
use beui::CursorIcon;
use beui_renderer_wgpu::mips::{Copier, Mips, level, levels};

use super::{
    ROOT_PASSES, Requests, RootShell, RootWindow, Taken, platform,
    window::{self, Shown, ShownLayers},
};

/// The root over be-root.
pub(super) struct Over {
    /// Its module, by its path among the files shipped with the host.
    pub(super) app: String,
    pub(super) root: Option<Root>,
    display: be_wasm_host::Display,
    gpu: Option<Gpu>,
    /// The host's window's input since the root was last handed it.
    pub(super) input: Vec<Taken>,
    /// When it wants its next frame, in its time.
    pub(super) next: Option<Duration>,
    /// What the compositor's windows are, as the root last said (`compositor.set-windows`).
    placed: Vec<PlacedWindow>,
    /// The windows the compositor's last frame was asked for.
    asked_for: Vec<ShownWindow>,
    /// What the compositor asked of its windows, which the root is yet to be shown.
    requests: Vec<WindowRequest>,
    pictures: BTreeMap<WindowId, Pictured>,
    /// How many images the root was offered.
    images: u64,
    /// Whether the session was locked as the pictures were last shown.
    locked: bool,
}

/// What the compositor's windows are drawn with.
struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    copier: Copier,
    /// Names the pipelines the quads are drawn with (`Pipelines::of`).
    renderer: u64,
}

/// What one of the compositor's windows shows.
#[derive(Default)]
struct Pictured {
    drawn: Rc<RefCell<Vec<(Layer, Shown)>>>,
    image: Option<Image>,
    /// How often it was drawn.
    times: u64,
    asked: Option<AskedOfWindow>,
}

struct Image {
    id: u64,
    texture: wgpu::Texture,
    mips: Mips,
    layers: ShownLayers,
}

/// A renderer's id no beui renderer has, which count from 0.
static RENDERERS: AtomicU64 = AtomicU64::new(u64::MAX);

const ENCODED: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SRGB: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

impl Over {
    pub(super) fn new(app: String) -> Self {
        Self {
            app,
            root: None,
            display: be_wasm_host::Display::default(),
            gpu: None,
            input: Vec::new(),
            next: None,
            placed: Vec::new(),
            asked_for: Vec::new(),
            requests: Vec::new(),
            pictures: BTreeMap::new(),
            images: 0,
            locked: false,
        }
    }

    pub(super) fn start(
        &mut self,
        granted: std::path::PathBuf,
        device: be_wasm_root_api::Device,
        sim: Option<&super::Sim>,
    ) -> Result<(), String> {
        let (root, display) = window::start(
            &self.app,
            granted,
            device,
            be_host_root::Arguments::default(),
            Vec::new(),
            Vec::new(),
            sim,
            false,
        )?;
        *self = Self {
            root: Some(root.showing_compositor()),
            display,
            ..Self::new(std::mem::take(&mut self.app))
        };
        Ok(())
    }

    pub(super) fn connect(&mut self, setup: &be_lib_window_system::app::Setup, simulated: bool) {
        self.gpu = setup
            .get::<beui_renderer_wgpu::present::GpuSetup>()
            .map(|gpu| Gpu {
                copier: Copier::new(&gpu.device, ENCODED),
                device: gpu.device.clone(),
                queue: gpu.queue.clone(),
                renderer: RENDERERS.fetch_sub(1, Ordering::Relaxed),
            });
        if let Some(root) = &mut self.root {
            window::connect(root, &self.display, setup, simulated);
        }
    }

    /// The compositor's window the root gave the keyboard.
    pub(super) fn focused(&self) -> WindowId {
        let focused = self.placed.iter().find(|placed| placed.focused);
        focused.map_or(WindowId::MAIN, |placed| window_of(placed.window))
    }

    /// The compositor's windows but its first.
    pub(super) fn open_windows(&self) -> Vec<WindowId> {
        let placed = self.placed.iter().map(|placed| window_of(placed.window));
        placed.filter(|window| !window.is_main()).collect()
    }

    /// Where the compositor's `window` shows in the host's: its bounds there, in points, and how
    /// its points map to them. None while it does not show.
    pub(super) fn shown(&self, window: WindowId) -> Option<(beui::Rect, Affine)> {
        let placed = self
            .placed
            .iter()
            .find(|placed| window_of(placed.window) == window)?;
        let fit = placed.fit?;
        let transform = Affine {
            xx: fit.xx,
            xy: fit.xy,
            yx: fit.yx,
            yy: fit.yy,
            x: fit.dx,
            y: fit.dy,
        };
        let size = beui::vec2(placed.size.width, placed.size.height);
        let bounds = transform.bounds(beui::Rect::from_min_size(beui::Pos2::ZERO, size));
        Some((bounds, transform))
    }

    pub(super) fn asked(&mut self, requests: Vec<WindowRequest>) {
        self.requests.extend(requests);
    }

    /// The windows the compositor's next frame is drawn in: `main` for its first until the root
    /// said.
    fn windows(&mut self, main: ShownWindow) -> Vec<ShownWindow> {
        let (first, others): (Vec<_>, Vec<_>) = self
            .placed
            .iter()
            .map(|placed| ShownWindow {
                window: placed.window,
                size: placed.size,
            })
            .partition(|window| window.window.is_none());
        self.asked_for = std::iter::once(first.first().copied().unwrap_or(main))
            .chain(others)
            .collect();
        self.asked_for.clone()
    }

    fn host_popups(&self) -> Vec<be_wasm_root_api::HostPopup> {
        window::host_popups(self.pictures.values().map(|pictured| &pictured.drawn))
    }

    /// Draws the compositor's frame, `list`, which `asked` what it did of its windows, into their
    /// pictures.
    fn draw(
        &mut self,
        desktop: bool,
        compositor: &mut Root,
        list: LayerList,
        asked: Vec<AskedOfWindow>,
    ) {
        let mut shown = window::resolve(desktop, compositor, list, |_| Some(beui::Vec2::ZERO));
        self.retain(|window, over| {
            let mut windows = over.iter();
            windows.any(|shown| window_of(shown.window) == window)
        });
        for ShownWindow { window, size } in self.asked_for.clone() {
            let layers = shown.remove(&window_of(window)).unwrap_or_default();
            let pictured = self.pictures.entry(window_of(window)).or_default();
            pictured.asked = asked.iter().find(|asked| asked.window == window).cloned();
            let pixels = |points: f32| (points * size.pixels_per_point).round().max(1.0) as u32;
            let offered = pictured.draw(
                layers,
                (pixels(size.width), pixels(size.height)),
                size.pixels_per_point,
                self.gpu.as_ref(),
                &mut self.images,
            );
            if let Some((old, new)) = offered {
                if let Some(old) = old {
                    withdraw(&old, self.gpu.as_ref(), self.root.as_ref());
                }
                if let Some(root) = &self.root {
                    root.offer_image(new.0, Some(new.1));
                }
            }
        }
        self.show();
    }

    fn retain(&mut self, keeps: impl Fn(WindowId, &[ShownWindow]) -> bool) {
        let (asked_for, gpu, root) = (&self.asked_for, self.gpu.as_ref(), self.root.as_ref());
        self.pictures.retain(|window, pictured| {
            let kept = keeps(*window, asked_for);
            if let (false, Some(image)) = (kept, &pictured.image) {
                withdraw(image, gpu, root);
            }
            kept
        });
    }

    /// Shows the root the pictures, and what the compositor asked since it was last shown them.
    fn show(&mut self) {
        let pictures = self
            .pictures
            .iter()
            .map(|(window, pictured)| {
                let asked = pictured.asked.clone();
                let asked = asked.unwrap_or_else(|| AskedOfWindow::nothing(None));
                Picture {
                    window: raw(*window),
                    image: pictured.image.as_ref().map(|image| image.id),
                    drawn: pictured.times,
                    cursor: match asked.cursor_window {
                        Some(program) => super::program_cursor(program).0.name().to_owned(),
                        None => asked.cursor,
                    },
                    pointer_locked: asked.pointer_locked,
                    every_sample: asked.every_sample,
                }
            })
            .collect();
        let requests = std::mem::take(&mut self.requests);
        let requests = (!requests.is_empty()).then(|| WindowRequest::encode_all(&requests));
        if let Some(root) = &mut self.root {
            root.show_pictures(pictures, requests);
        }
    }

    /// Takes every picture away, and what the host's window shows of the root.
    fn conceal(&mut self) {
        self.retain(|_, _| false);
        if let Some(root) = &mut self.root {
            root.forget_own_surfaces();
        }
        self.show();
    }
}

/// Stops offering `image`, emptied: the root may have imported it, and what it kept of it is all
/// the host can take back.
fn withdraw(image: &Image, gpu: Option<&Gpu>, root: Option<&Root>) {
    if let Some(gpu) = gpu {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for index in 0..image.texture.mip_level_count() {
            clear(&mut encoder, &level(&image.texture, index));
        }
        gpu.queue.submit([encoder.finish()]);
    }
    if let Some(root) = root {
        root.offer_image(image.id, None);
    }
}

fn raw(window: WindowId) -> Option<u64> {
    (!window.is_main()).then(|| window.raw())
}

fn window_of(raw: Option<u64>) -> WindowId {
    raw.map_or(WindowId::MAIN, WindowId::from_raw)
}

fn clear<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("a window's picture"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// An image to stop offering, if any, and one to offer in its place.
type Offered = (Option<Image>, (u64, wgpu::Texture));

impl Pictured {
    /// Shows `layers` in the picture, `size` pixels, drawing it again only if they changed.
    /// Answers the image to offer if it is another than before.
    fn draw(
        &mut self,
        layers: Vec<(Layer, Shown)>,
        size: (u32, u32),
        pixels_per_point: f32,
        gpu: Option<&Gpu>,
        images: &mut u64,
    ) -> Option<Offered> {
        let changed = window::changed_area(&self.drawn.borrow(), &layers, Shown::change)
            .is_none_or(|area| !area.is_empty());
        *self.drawn.borrow_mut() = layers;
        let gpu = gpu?;
        let largest = gpu.device.limits().max_texture_dimension_2d;
        let size = (size.0.min(largest), size.1.min(largest));
        let same = |image: &&Image| (image.texture.width(), image.texture.height()) == size;
        let kept = self.image.as_ref().filter(same).is_some();
        if kept && !changed {
            return None;
        }
        let mut old = None;
        if !kept {
            *images += 1;
            old = self
                .image
                .replace(Image::new(gpu, *images, size, &self.drawn));
        }
        let image = self.image.as_ref()?;
        image.draw(gpu, pixels_per_point);
        self.times += 1;
        (!kept).then(|| (old, (image.id, image.texture.clone())))
    }
}

impl Image {
    fn new(gpu: &Gpu, id: u64, size: (u32, u32), drawn: &Rc<RefCell<Vec<(Layer, Shown)>>>) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a window's picture"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels(size),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ENCODED,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[SRGB],
        });
        Self {
            id,
            mips: gpu.copier.mips(&gpu.device, &texture),
            texture,
            layers: ShownLayers::new(Rc::clone(drawn), Rc::default()),
        }
    }

    fn draw(&self, gpu: &Gpu, pixels_per_point: f32) {
        use beui::native::{Draw, DrawAt};
        let (width, height) = (self.texture.width() as f32, self.texture.height() as f32);
        let at = DrawAt {
            rect: [0.0, 0.0, width, height],
            clip: [0.0, 0.0, width, height],
            screen: beui::vec2(width, height),
            pixels_per_point,
            format: SRGB,
            renderer: gpu.renderer,
            composited: false,
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.layers
            .prepare(&gpu.device, &gpu.queue, &mut encoder, at);
        // Through an sRGB view, so it holds sRGB-encoded values, as what an app presents does.
        let view = self.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(SRGB),
            mip_level_count: Some(1),
            ..Default::default()
        });
        self.layers.paint(&mut clear(&mut encoder, &view), at);
        gpu.copier.draw_mips(&mut encoder, &self.mips);
        gpu.queue.submit([encoder.finish()]);
    }
}

impl RootShell {
    /// What the compositor's next frame is asked for, drawn in the windows the root over it says.
    pub(super) fn windows_in_space(&mut self, request: &mut FrameRequest) {
        let Some(over) = &mut self.over else {
            return;
        };
        let main = request.windows[0];
        request.windows = over.windows(main);
        request.host_popups = over.host_popups();
    }

    /// Takes the pictures away as the session locks: before a frame drawn with the lock is
    /// shown, and before the root over the compositor draws again.
    fn conceal_the_locked(&mut self) {
        let locked = platform::locked(&self.core);
        if let Some(over) = &mut self.over
            && std::mem::replace(&mut over.locked, locked) != locked
            && locked
        {
            over.conceal();
        }
    }

    /// Shows the compositor's frame in its windows' pictures: while the session is locked, only
    /// one drawn with its lock reaches here (`show_window`).
    pub(super) fn show_pictures(&mut self, list: LayerList, asked: Vec<AskedOfWindow>) {
        self.conceal_the_locked();
        if let (Some(over), Some(compositor)) = (&mut self.over, &mut self.root) {
            over.draw(self.core.desktop, compositor, list, asked);
        }
    }

    /// Steps the compositor as far as it goes without waiting on its apps, and answers what its
    /// last whole frame asks of its windows, if it drew one. The next is begun as one is done,
    /// so apps that draw at every frame of the host's do.
    pub(super) fn step_compositor(
        &mut self,
        context: &beui::native::Context,
        time: Duration,
        area: beui::Rect,
        deadline: Instant,
    ) -> Option<RootWindow> {
        let mut shown = None;
        for pass in 0..ROOT_PASSES {
            if let Some(Err(why)) = self.sim.as_ref().map(super::Sim::run_rounds) {
                self.stopped(&why);
                return None;
            }
            let begun = self.root.as_ref()?.drawing();
            if !begun {
                let request = self.request(context, time, area);
                if let Err(why) = self.root.as_mut()?.begin_frame(request, deadline) {
                    self.stopped(&why);
                    return None;
                }
            }
            match self.root.as_mut()?.poll_frame() {
                Polled::Pending { until } => {
                    let wait = until.saturating_duration_since(Instant::now());
                    context.request_repaint_after(wait);
                    return shown;
                }
                Polled::Drawn(Err(why)) => {
                    self.stopped(&why);
                    return None;
                }
                Polled::Drawn(Ok(done)) => {
                    let left = self.root.as_ref()?.host_sent();
                    shown = Some(self.served(context, time, done)?);
                    if !begun && self.root.as_ref()?.host_sent() <= left {
                        return shown;
                    }
                }
            }
            if pass + 1 == ROOT_PASSES {
                context.request_repaint();
            }
        }
        shown
    }

    /// Asks the root over the compositor for its frame, shows it, and hands the compositor what
    /// it asked of its windows.
    pub(super) fn frame_over(
        &mut self,
        context: &beui::native::Context,
        time: Duration,
        area: beui::Rect,
    ) {
        self.conceal_the_locked();
        let windows = self.host_window(context, area);
        let request = self.request_in(context, time, windows);
        let Some(over) = &mut self.over else {
            return;
        };
        let input = std::mem::take(&mut over.input);
        let origin = self.time_origin.unwrap_or_else(|| context.clock().now());
        let clocks = self.clock_held;
        let Some(root) = &mut over.root else {
            return;
        };
        super::set_clocks(root, clocks);
        let drawn = super::hand(root, input, origin)
            .and_then(|()| root.frame(request, Instant::now()))
            .and_then(|done| {
                let layers = done.layers.as_deref().unwrap_or_default();
                Ok((LayerList::decode(layers)?, done))
            });
        let (list, done) = match drawn {
            Ok(drawn) => drawn,
            Err(why) => {
                let why = format!("{}, which shows its windows, stopped: {why}", over.app);
                return self.stopped(&why);
            }
        };
        over.next = done.next.map(Duration::from_nanos);
        for file in root.take_dropped_let_go() {
            if let Some(file) = self.dropped.remove(&file) {
                super::let_go(&file);
            }
        }
        if let Some(painted) = root.take_paintings() {
            self.painting = false;
            self.surfaces.painted(&over.app, painted);
        }
        if let Some(reached) = root.take_hit() {
            self.hitting = false;
            let layer = reached.map(be_lib_layers::LayerId);
            self.hit = Some(super::reached_by_press(&self.layers, layer));
        }
        let asked = done
            .windows
            .into_iter()
            .next()
            .unwrap_or_else(|| AskedOfWindow::nothing(None));
        self.requests = Requests {
            cursor: CursorIcon::from_name(&asked.cursor).unwrap_or_default(),
            cursor_window: None,
            pointer_locked: asked.pointer_locked,
            every_sample: asked.every_sample,
            ..self.requests
        };
        if context.drive().automated()
            && let Some(main) = list.windows.iter().find(|window| window.window.is_none())
        {
            self.layers.clone_from(main);
        }
        self.surfaces.show(false, root, list, &mut self.document);
        let asked = root.take_asked_of_compositor();
        if asked.is_empty() {
            return;
        }
        if let Err(why) = self.take_asked(asked, origin) {
            self.stopped(&why);
        }
        // The compositor hears it with the next host frame.
        context.request_repaint();
    }

    fn take_asked(&mut self, asked: Vec<Asked>, origin: Instant) -> Result<(), String> {
        for asked in asked {
            match asked {
                Asked::Windows { windows, reports } => {
                    self.window_reports
                        .extend(WindowReport::decode_all(&reports)?);
                    if let Some(over) = &mut self.over {
                        over.placed = windows;
                    }
                }
                Asked::Input {
                    window,
                    scale,
                    events,
                } => {
                    let events = be_lib_ui_types::input::decode(&events)?;
                    self.input.extend(events.into_iter().map(|event| {
                        let at = event.time.map(|at| origin + Duration::from_nanos(at));
                        Taken::Input(window_of(window), event.input, scale, at)
                    }));
                }
                Asked::Files { window, drag } => {
                    self.input.push(Taken::Files(window_of(window), drag));
                }
            }
        }
        Ok(())
    }
}
