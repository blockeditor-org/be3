//! Another root over be-root, which shows its windows in space (be-space, under
//! `BEUI_LAYERS=space`; projects/be3/guides/beui/space.md): the host's window is that root's, and
//! be-root's windows, the compositor's, are drawn into a picture each, which that root is given
//! by `be3:root/compositor` with what be-root asks of them. It says what the windows are to be
//! and hands them their input, which the compositor hears with its next frame.
//!
//! The host steps the compositor on its frame thread, at its own pace
//! (`RootShell::step_compositor`), and the root over it draws on a thread of its own from the
//! latest pictures (be-host-space), however long an app or the compositor takes. With the clock
//! stopped the compositor's frame is drawn whole before it, and the host waits for its, so what a
//! host frame shows does not depend on how fast the machine is. As that root stops, be-root's
//! windows show in the host's as ever (`RootShell::leave_space`).
//!
//! A picture withdrawn is emptied once that root drew without it, so a window drawn at another
//! size never shows blank, and as the session locks all are (`Over::conceal`): a root that goes on
//! drawing one it was given draws nothing, and is given no other until be-root draws its lock
//! screen. What a root copied out of a picture into a texture of its own
//! is out of the host's reach: the host forgets the surfaces it showed until then, but not what
//! the root presents next.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

use be_host_root::aside::{Ask, Handed, Pace, Start};
use be_host_space::Space;
use be_lib_glass::Eye;
use be_lib_layers::{Affine, Layer, LayerList, Surface};
use be_lib_ui_types::window::{WindowId, WindowReport, WindowRequest};
use be_wasm_root_api::{AskedOfWindow, FrameRequest, Picture, PlacedWindow, SafeArea, ShownWindow};
use be_wasm_root_host::{Asked, Polled, Root};
use beui::CursorIcon;
use beui_renderer_wgpu::mips::{Copier, Mips, level, levels};

use super::{
    Requests, RootShell, RootWindow, Taken, platform,
    window::{self, Shown, ShownLayers},
};

/// The root over be-root.
pub(super) struct Over {
    /// Its module, by its path among the files shipped with the host.
    pub(super) app: String,
    pub(super) space: Option<Space>,
    display: be_wasm_host::Display,
    gpu: Option<Gpu>,
    /// The host's window's input since the root was last handed it.
    pub(super) input: Vec<Taken>,
    /// What the compositor's windows are, as the root last said (`compositor.set-windows`).
    placed: Vec<PlacedWindow>,
    /// The windows the compositor's last frame was asked for.
    asked_for: Vec<ShownWindow>,
    /// What the compositor asked of its windows, which the root is yet to be shown.
    requests: Vec<WindowRequest>,
    /// The windows it opened.
    opened: BTreeSet<WindowId>,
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
    display: be_wasm_host::Display,
    copier: Copier,
    glazier: Rc<window::Glazier>,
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
            space: None,
            display: be_wasm_host::Display::default(),
            gpu: None,
            input: Vec::new(),
            placed: Vec::new(),
            asked_for: Vec::new(),
            requests: Vec::new(),
            opened: BTreeSet::new(),
            pictures: BTreeMap::new(),
            images: 0,
            locked: false,
        }
    }

    pub(super) fn start(
        &mut self,
        device: be_wasm_root_api::Device,
        sim: Option<&super::Sim>,
    ) -> Result<(), String> {
        let display = window::display(sim.is_some());
        *self = Self {
            space: Some(Space::start(Start {
                app: self.app.clone(),
                device,
                display: display.clone(),
                clock: sim.map_or_else(Default::default, |sim| sim.clock.clone()),
                pacer: sim.map(|sim| sim.pacer.clone()),
            })?),
            display,
            ..Self::new(std::mem::take(&mut self.app))
        };
        Ok(())
    }

    /// Connects it to the window's `setup`, sharing the device `root` drew on first.
    pub(super) fn connect(
        &mut self,
        setup: &be_lib_window_system::app::Setup,
        root: &be_wasm_host::Display,
        simulated: bool,
    ) {
        if !self.display.connect_beside(root) {
            window::connect_display(&self.display, setup, simulated);
        }
        let glazier = Rc::new(window::Glazier::default());
        glazier.wakes(setup.waker.clone());
        self.gpu = setup
            .get::<beui_renderer_wgpu::present::GpuSetup>()
            .map(|gpu| Gpu {
                copier: self
                    .display
                    .making(|cache| Copier::new(&gpu.device, ENCODED, cache)),
                glazier,
                device: gpu.device.clone(),
                queue: gpu.queue.clone(),
                display: self.display.clone(),
                renderer: RENDERERS.fetch_sub(1, Ordering::Relaxed),
            });
        if let Some(space) = &self.space {
            let waker = setup.waker.clone();
            space.on_wake(move || waker.wake());
        }
    }

    /// Whether what draws the glass in its pictures is being made (`Glazier::making`).
    pub(super) fn making_glass(&self) -> bool {
        self.gpu.as_ref().is_some_and(|gpu| gpu.glazier.making())
    }

    /// When it wants its next frame, if the host asks for each.
    pub(super) fn next(&self) -> Option<Duration> {
        self.space.as_ref()?.next()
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
        for request in &requests {
            match request {
                WindowRequest::Open { .. } => self.opened.insert(request.window()),
                WindowRequest::Close(window) => self.opened.remove(window),
                _ => false,
            };
        }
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
                safe_area: SafeArea::default(),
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
        let mut shown = window::resolve(desktop, window::textures(compositor, &list), list, |_| {
            Some(beui::Vec2::ZERO)
        });
        self.retain(|window, over| {
            let mut windows = over.iter();
            windows.any(|shown| window_of(shown.window) == window)
        });
        let glazed = self
            .gpu
            .as_ref()
            .is_some_and(|gpu| gpu.glazier.newly_ready());
        for ShownWindow { window, size, .. } in self.asked_for.clone() {
            let layers = shown.remove(&window_of(window)).unwrap_or_default();
            let pictured = self.pictures.entry(window_of(window)).or_default();
            pictured.asked = asked.iter().find(|asked| asked.window == window).cloned();
            let pixels = |points: f32| (points * size.pixels_per_point).round().max(1.0) as u32;
            let offered = pictured.draw(
                layers,
                (pixels(size.width), pixels(size.height)),
                size.pixels_per_point,
                glazed,
                self.gpu.as_ref(),
                &mut self.images,
            );
            if let (Some((old, (new, texture))), Some(space)) = (offered, &self.space) {
                if let Some(old) = old {
                    space.offer(old, None);
                }
                space.offer(new, Some(texture));
            }
        }
        self.show();
    }

    fn retain(&mut self, keeps: impl Fn(WindowId, &[ShownWindow]) -> bool) {
        let (asked_for, space) = (&self.asked_for, self.space.as_ref());
        self.pictures.retain(|window, pictured| {
            let kept = keeps(*window, asked_for);
            if let (false, Some(image), Some(space)) = (kept, &pictured.image, space) {
                space.offer(image.id, None);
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
        if let Some(space) = &self.space {
            space.show(pictures, requests);
        }
    }

    /// Takes every picture away, and any frame drawn from them that is not shown yet.
    fn conceal(&mut self) {
        self.pictures.clear();
        if let Some(space) = &self.space {
            self.empty(&space.images());
            space.conceal();
        }
        self.show();
    }

    /// Empties `images`, which the root is no longer to show: it may have imported one, and what
    /// it kept of it is all the host can take back.
    fn empty(&self, images: &[wgpu::Texture]) {
        let (Some(gpu), false) = (&self.gpu, images.is_empty()) else {
            return;
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for image in images {
            for index in 0..image.mip_level_count() {
                clear(&mut encoder, &level(image, index));
            }
        }
        gpu.queue.submit([encoder.finish()]);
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

/// The image to stop offering, if any, and the one to offer in its place.
type Offered = (Option<u64>, (u64, wgpu::Texture));

impl Pictured {
    /// Shows `layers` in the picture, `size` pixels, drawing it again only if they changed, or if
    /// what draws glass is `glazed` since.
    /// Answers the image to offer if it is another than before.
    fn draw(
        &mut self,
        mut layers: Vec<(Layer, Shown)>,
        size: (u32, u32),
        pixels_per_point: f32,
        glazed: bool,
        gpu: Option<&Gpu>,
        images: &mut u64,
    ) -> Option<Offered> {
        let was = self.drawn.borrow();
        let eye = Eye {
            size: beui::vec2(size.0 as f32, size.1 as f32) / pixels_per_point,
            pixels_per_point,
        };
        window::keep_glass(&was, &mut layers, eye);
        let changed = window::changed_area(&was, &layers, eye);
        drop(was);
        let changed = glazed || changed.is_none_or(|changed| !changed.shown.is_empty());
        *self.drawn.borrow_mut() = layers;
        let gpu = gpu?;
        let largest = gpu.device.limits().max_texture_dimension_2d;
        let size = (size.0.min(largest), size.1.min(largest));
        let same = |image: &&Image| (image.texture.width(), image.texture.height()) == size;
        let kept = self.image.as_ref().filter(same).is_some();
        if let Some(image) = self.image.as_ref().filter(|_| changed) {
            image.layers.moved();
        }
        if kept && !changed {
            return None;
        }
        let mut old = None;
        if !kept {
            *images += 1;
            old = self
                .image
                .replace(Image::new(gpu, *images, size, &self.drawn))
                .map(|old| old.id);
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
            layers: ShownLayers::new(
                Rc::clone(drawn),
                Rc::default(),
                gpu.display.clone(),
                Rc::clone(&gpu.glazier),
                Rc::default(),
            ),
        }
    }

    fn draw(&self, gpu: &Gpu, pixels_per_point: f32) {
        use beui::native::{Draw, DrawAt};
        let (width, height) = (self.texture.width() as f32, self.texture.height() as f32);
        let at = DrawAt {
            rect: [0.0, 0.0, width, height],
            clip: [0.0, 0.0, width, height],
            damage: beui::Rect::from_min_size(beui::Pos2::ZERO, beui::vec2(width, height)).into(),
            screen: beui::vec2(width, height),
            pixels_per_point,
            format: SRGB,
            renderer: gpu.renderer,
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

    /// Takes the pictures away as the session locks, and what the host's window shows of the root
    /// over the compositor: before a frame drawn with the lock is shown, and before that root's
    /// next frame is.
    fn conceal_the_locked(&mut self) {
        let locked = platform::locked(&self.core);
        if let Some(over) = &mut self.over
            && std::mem::replace(&mut over.locked, locked) != locked
            && locked
        {
            over.conceal();
            let nothing = LayerList::default();
            self.surfaces
                .show(false, |_| None, nothing, &mut self.document);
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
    /// so apps that draw at every frame of the host's do; and again for what serving it sent, as
    /// long as the host's frame has room for another (`passes_again`).
    pub(super) fn step_compositor(
        &mut self,
        context: &beui::native::Context,
        time: Duration,
        area: beui::Rect,
        deadline: Instant,
    ) -> Option<RootWindow> {
        let mut shown = None;
        let mut passes = 0;
        let mut longest_work = Duration::ZERO;
        loop {
            let started = Instant::now();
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
                    passes += 1;
                    longest_work = longest_work.max(started.elapsed());
                    let served = self.root.as_ref()?.host_sent() > left;
                    if !begun && !self.passes_again(served, passes, longest_work, deadline) {
                        if served {
                            context.request_repaint();
                        }
                        return shown;
                    }
                }
            }
        }
    }

    /// Asks the root over the compositor for its frame, shows the last it drew, and hands the
    /// compositor what it asked of its windows.
    pub(super) fn frame_over(
        &mut self,
        context: &beui::native::Context,
        time: Duration,
        area: beui::Rect,
    ) {
        self.conceal_the_locked();
        let windows = self.host_window(context, area);
        let request = self.request_in(context, time, windows);
        let origin = self.time_origin.unwrap_or_else(|| context.clock().now());
        let Some(over) = &mut self.over else {
            return;
        };
        let input = std::mem::take(&mut over.input);
        let Some(space) = &over.space else {
            return;
        };
        let handed = super::runs(input, origin).filter_map(|(_, run)| match run {
            super::Run::Input { scale, events } => Some(Handed::Input { scale, events }),
            super::Run::Files(drag) => Some(Handed::Files(drag)),
            // Its tree is the compositor's, which takes the actions on it.
            super::Run::Act(_) => None,
        });
        space.hand(handed.collect());
        space.ask(Ask {
            request,
            pace: match self.clock_held {
                Some(at) => Pace::Turns(at),
                None => Pace::Own(context.pacing().refresh_interval()),
            },
            wall: super::pinned_wall_clock(),
        });
        let taken = match space.take() {
            Ok(taken) => taken,
            Err(why) => {
                return self.leave_space(context, &why);
            }
        };
        over.empty(&space.take_withdrawn(taken.heard));
        for file in taken.let_go {
            if let Some(file) = self.dropped.remove(&file) {
                beui_host::native::files::let_go(file.source);
            }
        }
        if let Some(painted) = taken.painted {
            self.painting = false;
            self.surfaces.painted(&over.app, painted);
        }
        if let Some(reached) = taken.hit {
            self.hitting = None;
            let layer = reached.map(be_lib_layers::LayerId);
            self.hit = Some(super::reached_by_press(&self.layers, layer));
        }
        if let Some(drawn) = taken.drawn {
            self.requests = Requests {
                cursor: CursorIcon::from_name(&drawn.asked.cursor).unwrap_or_default(),
                cursor_window: None,
                pointer_locked: drawn.asked.pointer_locked,
                every_sample: drawn.asked.every_sample,
                handles_back: drawn.asked.handles_back,
                ..self.requests
            };
            let mut layers = drawn.layers;
            self.surfaces.move_under(&mut layers);
            let mut windows = layers.windows.iter();
            if context.drive().automated()
                && let Some(main) = windows.find(|window| window.window.is_none())
            {
                self.layers.clone_from(main);
            }
            let texture = |surface| match surface {
                Surface::Root(surface) => {
                    window::texture(drawn.surfaces.get(&surface), drawn.draws)
                }
                _ => None,
            };
            self.surfaces
                .show(false, texture, layers, &mut self.document);
        }
        if taken.asked.is_empty() {
            return;
        }
        if let Err(why) = self.take_asked(taken.asked, origin) {
            return self.leave_space(context, &why);
        }
        // The compositor hears it with the next host frame.
        context.request_repaint();
    }

    /// Has the compositor's windows show in the host's as with no root over it, which stopped for
    /// `why`: its first fills it, and those it opened are closed.
    fn leave_space(&mut self, context: &beui::native::Context, why: &str) {
        let Some(over) = self.over.take() else {
            return;
        };
        eprintln!(
            "be-host: {}, which showed the windows of {}, stopped: {why}",
            over.app, self.app
        );
        // It answers no hit any more: the compositor does.
        self.hit_at = self.hit_at.or(self.hitting.take());
        let closed = over.opened.iter().copied().map(WindowReport::Closed);
        self.window_reports.extend(closed);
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
