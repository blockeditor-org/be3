//! beui on a root guest's own surfaces (projects/be3/plans/host_as_platform_adapter.md, The root guest): a beui
//! document, run by beui's runner as any beui program is, drawn with beui's wgpu renderer over
//! `be3:gpu` into one of be-sdk-root's `OwnSurface`s, which the root names in its layer list as
//! `Surface::Root`. The pixels never leave the host's device.
//!
//! `BeuiRoot` is what every surface of one root shares: the device `be3:gpu` gives it, the
//! fonts its host gave (`be3:root`'s `host.fonts`) and the frame clock its host hands each frame.
//! A character none of those faces draws its documents ask the host for (`host.fallbacks`), and
//! every document draws again with the faces the host answers.
//! A host that does not draw (`be3:root`'s `host.draws`; be-host under `BEUI_RENDERER=none`)
//! gives no device: its documents run with no renderer, so they paint (`BeuiSurface::paintings`)
//! but never draw or present, and the root spawns its apps not to draw either
//! (`BeuiRoot::draws`).
//! `BeuiSurface` is one document on one surface, one window of a beui program of its own: it
//! hears what the root's router lands on the surface (be-sdk-root's `Embedding::input` and
//! `drew`), in its points, and draws when it heard something, was woken (an async memo's wake),
//! or asked for a frame by now (an animation, a repaint after a delay, a timer). One shown across
//! displays is still one document, laid out once at the lowest of their scales, and drawn on a
//! surface for each (`Canvas`) at that display's own.
//!
//! A document that shows only overlays over a clear window, as the root's toasts do,
//! is hit only where they are: its layer takes `BeuiSurface::overlay_area`, the rects its
//! overlays take the pointer in, as its hit area, and what lies under it takes the rest.
//!
//! A document's window has the host's clipboard (`be3:root`'s `host.copy` and `host.paste`), and
//! its focused field's input method area (`BeuiSurface::ime`) is the one the root hands its host,
//! which shows the platform's input method there and delivers what it types as input, which the
//! root's router lands on the focused surface.
//!
//! A root links it as an app links be-sdk-beui: against the app libraries, whose beui library
//! holds beui, its runner, its renderer and its fonts
//! (projects/be3/decisions/a_root_links_beui_as_an_app_does.md). be-sdk-root itself stays free of any GUI
//! framework; this is the beui half beside it.

use std::{
    any::Any,
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use be_lib_geometry::Pos2;
use be_lib_layers::{Area, Layer, LayerId, PressAreas, Surface};
use be_lib_ui_types::effect::{EffectPane, EffectSlab};
use be_lib_ui_types::{ClipItem, Fonts, ImeArea};
use be_lib_window_system::app::{SafeArea, Setup, Waker};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::platform::{Lost, PlatformHandle};
use be_sdk_root::{Delivery, OwnShown, OwnSurface, OwnTree};
use be_wasm_root_api::host::guest as host;
use beui_core::accesskit::TreeUpdate;
use beui_core::context::{Context, RendererInfo};
use beui_core::display::{Group, Layer as Drawing};
use beui_core::frame_output::WindowOutput;
use beui_core::painting::{Painting, Punches, painting};
use beui_core::program::Program;
use beui_core::rescaled::Rescaled;
use beui_core::window::TabEnd;
use beui_font_skrifa::{FontBytes, FontData, FontLibrary, FontSources, SkrifaFonts};
use beui_renderer_wgpu::{Repaint, Resources};
use beui_runner::renderer::{Loaded, NoRenderer, Renderer};
use beui_runner::{Incoming, Runner};
use beui_types::geometry::Region;
use beui_types::{
    ActionInfo, Color32, HostTransform, Modifiers, NodeId, Preferences, Rect, Sides, Vec2,
    WindowId, vec2,
};

/// How far a pane may lie over something placed, in points, before it is over it: places are rounded.
const OVERLAP: f32 = 0.5;

/// A pane of an effect as `BeuiSurface::slabs` places it.
struct Piece {
    own: Rect,
    /// Its `paint_order`: its layer, then where it is in that.
    order: Vec<usize>,
    pane: EffectPane,
    /// How many of what is placed lie under its slab, its layer, and how many slabs of those lie
    /// under this one.
    slab: (usize, usize, usize),
}

/// Sorts `panes` as they are painted and puts each in the lowest slab that lies over all of
/// `placed`, by its paint order and place, and of `panes` that it is painted over. One that another
/// holds is of the same slab.
fn stack(panes: &mut [Piece], mut placed: Vec<(Vec<usize>, Rect)>) {
    let layer = |order: &[usize]| order.first().copied().unwrap_or(0);
    placed.sort_by(|(left, _), (right, _)| left.cmp(right));
    panes.sort_by(|left, right| left.order.cmp(&right.order));
    for at in 0..panes.len() {
        let (before, rest) = panes.split_at_mut(at);
        let Piece {
            own, order, slab, ..
        } = &mut rest[0];
        let of = layer(order);
        let under = placed.iter().rposition(|(placed, rect)| {
            layer(placed) < of || *placed < *order && own.intersect(*rect).is_positive()
        });
        let over = before.iter().filter_map(|piece| {
            let (under, layer_, level) = piece.slab;
            let holds = order.starts_with(&piece.order);
            // What is held may be too thin to lie over anything.
            let over = holds || own.intersect(piece.own).is_positive();
            (over && layer(&piece.order) == of).then_some((
                under,
                layer_,
                level + usize::from(!holds),
            ))
        });
        *slab = over.fold((under.map_or(0, |last| last + 1), of, 0), Ord::max);
    }
}

/// What the surfaces of one root drawn with beui share.
#[derive(Clone)]
pub struct BeuiRoot(Rc<Shared>);

struct Shared {
    /// The device `be3:gpu` gave, none when the host has none.
    gpu: Option<Gpu>,
    fonts: FontLibrary,
    /// The characters no face draws that the host is yet to be asked for (`host.fallbacks`).
    missing: Rc<RefCell<Vec<char>>>,
    /// Each surface's wake and the flag it sets, which faces the host adds wake: the surface
    /// is gone once its flag is.
    surfaces: RefCell<Vec<(std::sync::Weak<AtomicBool>, Arc<dyn Fn() + Send + Sync>)>>,
    /// The instant the frame clock's zero is at, so beui's clock reads the host's frame time.
    epoch: Instant,
    /// The frame clock's time and the wall clock at it, as the host handed them last.
    clock: Cell<(Duration, Duration)>,
    /// Whether the host delivers the paste shortcut as a paste itself (`host.paste-shortcut`).
    paste_shortcut: Cell<bool>,
    /// Whether the host has the platform's share sheet (`host.share-sheet`).
    share_sheet: Cell<bool>,
    /// The person's preferences as the host resolved them last (`frame-request.preferences`).
    preferences: Cell<Preferences>,
}

impl BeuiRoot {
    /// The device `be3:gpu` gives the root if its host `draws` (`host.draws`'s answer), and the
    /// fonts its host gave (`host.fonts`'s answer: be-sdk-api's `Fonts`, encoded), at the frame
    /// clock's `time` and the host's `wall_clock`, as `frame-request` carries them.
    pub fn new(
        fonts: &[u8],
        draws: bool,
        time: Duration,
        wall_clock: Duration,
    ) -> Result<Self, String> {
        let fonts: Fonts = be_wasm_ops::decode(fonts).ok_or("the host's fonts cannot be read")?;

        // A character none of these has is asked of the host after the frame that missed it
        // (`ask_fallbacks`): the library asks for each once.
        let missing = Rc::<RefCell<Vec<char>>>::default();
        let missed = Rc::clone(&missing);
        let fonts = FontLibrary::new(FontSources::of_faces(fonts.faces.into_iter().map(|face| {
            let data = FontData::new(FontBytes::Shared(Arc::from(face.data)), face.index);
            (face.role, data)
        })))
        .with_fallback(move |character| {
            missed.borrow_mut().push(character);
            None
        });
        // A host that does not draw has no device: asking it for one would stop the root.
        let gpu = match draws {
            true => {
                let (device, queue) = be_wasm_gpu_guest::request_device(&wgpu::DeviceDescriptor {
                    label: Some("root device"),
                    required_limits: be_wasm_gpu_guest::limits(),
                    ..Default::default()
                })?;
                Some(Gpu {
                    lost: beui_renderer_wgpu::watch_loss(&device),
                    device,
                    queue,
                })
            }
            false => None,
        };
        // Real time once, for where the frame clock's zero lies; beui reads only the host's
        // times after.
        let real = Instant::now();
        Ok(Self(Rc::new(Shared {
            gpu,
            fonts,
            missing,
            surfaces: RefCell::default(),
            epoch: real.checked_sub(time).unwrap_or(real),
            clock: Cell::new((time, wall_clock)),
            paste_shortcut: Cell::new(false),
            share_sheet: Cell::new(false),
            preferences: Cell::new(Preferences::default()),
        })))
    }

    /// Whether its surfaces draw: whether the host draws (`host.draws`). A root spawns its apps
    /// to draw (`SurfaceSpec::render`) only when it does, since they have a device only then.
    pub fn draws(&self) -> bool {
        self.0.gpu.is_some()
    }

    /// Whether the host delivers the paste shortcut (Ctrl+V) as a paste itself, as its
    /// `host.paste-shortcut` answers: then a document does not also ask the host to paste for
    /// it. False until set.
    pub fn set_paste_shortcut(&self, delivers: bool) {
        self.0.paste_shortcut.set(delivers);
    }

    /// Whether the host has the platform's share sheet, as its `host.share-sheet` answers: then
    /// a document shows its Share controls (beui's `use_share_sheet`). False until set.
    pub fn set_share_sheet(&self, sheet: bool) {
        self.0.share_sheet.set(sheet);
    }

    /// The host's clocks for the frame being drawn: the frame clock's `time` and the wall
    /// clock at it, which every document reads as its now.
    pub fn set_clock(&self, time: Duration, wall_clock: Duration) {
        self.0.clock.set((time, wall_clock));
    }

    /// The person's preferences as the host resolves them (`frame-request.preferences`), which
    /// every document draws in from its next frame. Answers whether they changed, when each
    /// document needs that frame now.
    pub fn set_preferences(&self, preferences: Preferences) -> bool {
        self.0.preferences.replace(preferences) != preferences
    }

    /// The person's preferences, as they were last set (`set_preferences`).
    pub fn preferences(&self) -> Preferences {
        self.0.preferences.get()
    }

    /// The frame clock's time the host handed last.
    pub fn time(&self) -> Duration {
        self.0.clock.get().0
    }

    /// Asks the host for faces that draw the characters no face drew since it last asked
    /// (`host.fallbacks`); the faces it answers are added, and every surface draws again with
    /// them.
    fn ask_fallbacks(&self) {
        let missing = std::mem::take(&mut *self.0.missing.borrow_mut());
        if missing.is_empty() {
            return;
        }
        let asked = host::fallbacks(missing);
        let root = Rc::downgrade(&self.0);
        be_wasm_ops::guest::spawn(async move {
            let Some(fonts) = asked
                .await
                .ok()
                .flatten()
                .and_then(|fonts| be_wasm_ops::decode::<Fonts>(&fonts))
            else {
                return;
            };
            let Some(root) = root.upgrade() else {
                return;
            };
            root.fonts.add_fallback(
                fonts
                    .faces
                    .into_iter()
                    .map(|face| FontData::new(FontBytes::Shared(Arc::from(face.data)), face.index))
                    .collect(),
            );
            let mut surfaces = root.surfaces.borrow_mut();
            surfaces.retain(|(woken, _)| woken.strong_count() > 0);
            for (woken, wake) in surfaces.iter() {
                if let Some(woken) = woken.upgrade() {
                    woken.store(true, Ordering::Release);
                    wake();
                }
            }
        });
    }

    /// Pins beui's clocks for `context` to the host's.
    fn pin(&self, context: &Context) {
        let (time, wall_clock) = self.0.clock.get();
        let now = self.0.epoch + time;
        context.clock().set(now);
        beui_core::timer::pin_wall_clock(Some((now, wall_clock)));
    }
}

/// The device the root's surfaces are drawn on.
#[derive(Clone)]
struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// Set once the host reports the device lost.
    lost: Lost,
}

/// Where a document is drawn: `size` pixels laid out at `raster` pixels a point, each part of it
/// on a surface of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub size: (u32, u32),
    pub raster: f32,
    pub parts: Vec<CanvasPart>,
}

/// The surface `surface`, which shows `area` of the document, in its points, at `raster` pixels a
/// point of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasPart {
    pub surface: u32,
    pub area: Rect,
    pub raster: f32,
}

impl Canvas {
    /// All of it on `surface`.
    fn whole(surface: u32, size: (u32, u32), raster: f32) -> Self {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(size.0 as f32, size.1 as f32) / raster);
        Self {
            size,
            raster,
            parts: vec![CanvasPart {
                surface,
                area,
                raster,
            }],
        }
    }
}

impl CanvasPart {
    /// The surface's size, in its pixels.
    pub fn size(&self) -> (u32, u32) {
        let side = |length: f32| ((length * self.raster).round() as u32).max(1);
        (side(self.area.width()), side(self.area.height()))
    }
}

/// When a document wants its next frame.
#[derive(Clone, Copy)]
enum Due {
    /// It heard input, was resized or is new.
    Now,
    /// At a time of the frame clock.
    At(Duration),
    /// An animation runs, drawn at this time: once the clock has moved on. Another frame at this
    /// time would move nothing, and the root goes over its surfaces several times a frame.
    After(Duration),
}

/// A beui document drawn on one of the root's own surfaces, or on several, each showing a part
/// of it.
pub struct BeuiSurface {
    root: BeuiRoot,
    runner: Runner,
    drawn: Rc<Drawn>,
    id: u32,
    canvas: Canvas,
    /// How far in from each side its window is kept clear, in points (`set_safe_area`).
    safe_area: Sides,
    /// Set by the document's waker: it wants a frame now.
    woken: Arc<AtomicBool>,
    /// Wakes the root, and so its host, for a frame of the document.
    wake: Arc<dyn Fn() + Send + Sync>,
    /// When the document wants its next frame: none until it hears input or is woken.
    due: Option<Due>,
    /// Where its document took input in its last frame.
    areas: Rc<RefCell<Areas>>,
    /// Which surface this is among every one made on its thread: a surface made in place of
    /// another keeps its id (`id`) but not this.
    serial: u64,
    /// The end of its document Tab went past since the root last took it (`take_tabbed_past`).
    tabbed_past: Option<TabEnd>,
    /// The chords nothing in it took since the root last took them (`take_unheard_keys`).
    unheard_keys: Vec<be_lib_ui_types::KeyChord>,
}

thread_local! {
    /// The serial the next surface made is given.
    static NEXT_SERIAL: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// What the renderer and the surface share.
struct Drawn {
    /// The size of all of the document, in its pixels.
    size: Cell<(u32, u32)>,
    parts: RefCell<Vec<DrawnPart>>,
    /// Whether nothing shows it, so it draws nothing (`BeuiSurface::show`).
    hidden: Cell<bool>,
    /// Why the last frame could not be drawn on one of the surfaces, if it could not.
    failed: RefCell<Option<String>>,
}

/// One surface a document is drawn on, and what its renderer keeps of it.
struct DrawnPart {
    surface: OwnSurface,
    shows: CanvasPart,
    renderer: Option<beui_renderer_wgpu::Renderer>,
    rescaled: Rescaled,
    /// Whether the surface needs drawing whole even if the output did not change: it was made
    /// or resized, or could not be drawn.
    stale: bool,
    /// What it shows, and the scale and background that was drawn at (none while it shows
    /// nothing).
    shown: be_wasm_gpu_guest::Shown,
    look: Option<(f32, Color32)>,
    /// What each of the document's frames changed of the surface's tree since the root last took it
    /// (`take_descriptions`).
    described: Vec<TreeUpdate>,
}

impl DrawnPart {
    fn new(shows: CanvasPart) -> Self {
        Self {
            surface: OwnSurface::new(shows.surface, shows.size()),
            shows,
            renderer: None,
            rescaled: Rescaled::default(),
            stale: true,
            shown: be_wasm_gpu_guest::Shown::default(),
            look: None,
            described: Vec::new(),
        }
    }

    /// Its tree's number (`Accessibility::set_parts`).
    fn number(&self) -> u64 {
        self.shows.surface.into()
    }
}

/// The surface's window, whose platform is the root's host: a copy and a paste go to the host's
/// clipboard through `be3:root` (`host.copy`, `host.paste`), a share to its share sheet
/// (`host.share`), and the host shows the platform's
/// input method and keyboard where the root says the focused field is (`frame-done`'s `ime`,
/// from `BeuiSurface::ime`). Choosing and saving files are the platform's own dialogs, which
/// `be3:root` does not carry yet, so the default answers that they are unavailable.
struct Window {
    /// Whether the host delivers the paste shortcut as a paste itself.
    paste_shortcut: bool,
    /// Whether the host has the platform's share sheet.
    share_sheet: bool,
}

impl PlatformHandle for Window {
    fn delivers_paste_shortcut(&self) -> bool {
        self.paste_shortcut
    }

    /// Copies the clip whole, since the host never asks the root back for a representation.
    fn copy(&mut self, clip: Clip) {
        clip.rendered_latest(|items| {
            let items: Vec<Vec<u8>> = items.iter().map(be_wasm_ops::encode).collect();
            be_wasm_ops::guest::spawn(async move {
                // A host that cannot hear it has stopped, which the root hears from its frames.
                let _ = host::copy(items).await;
            });
        });
    }

    /// Hands the clip whole to the host's share sheet (`host.share`).
    fn share(&mut self, clip: Clip) {
        clip.rendered(|items| {
            if items.is_empty() {
                return;
            }
            let items: Vec<Vec<u8>> = items.iter().map(be_wasm_ops::encode).collect();
            be_wasm_ops::guest::spawn(async move {
                // A host that cannot hear it has stopped, which the root hears from its frames.
                let _ = host::share(items).await;
            });
        });
    }

    fn has_share_sheet(&self) -> bool {
        self.share_sheet
    }

    /// Asks the host for the first of `formats` its clipboard holds; the answer reaches the
    /// document with the frame its waker asks for once it comes.
    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        let formats = formats.to_vec();
        be_wasm_ops::guest::spawn(async move {
            let pasted = host::paste(formats).await.ok().flatten();
            answer.send(pasted.and_then(|item| be_wasm_ops::decode::<ClipItem>(&item)));
        });
    }

    /// The host shows the platform's own keyboard where the input method's area is, so beui
    /// shows none of its own.
    fn shows_keyboard(&self) -> bool {
        true
    }
}

/// A program that shows one document, filling its window.
struct Showing {
    document: beui_core::document::Document,
    areas: Rc<RefCell<Areas>>,
}

/// Where a document took input in its last frame, in its points.
#[derive(Default)]
struct Areas {
    /// Its overlays (`BeuiSurface::overlay_area`).
    overlays: Vec<Rect>,
    /// Where it takes a press while the modifiers are held, ahead of what is placed over it
    /// (`PressAreas::claims`).
    claims: Vec<(Modifiers, Rect)>,
    /// Where a press leaves the keyboard where it is (`PressAreas::keeps_focus`).
    keeps_focus: Vec<Rect>,
}

impl Program for Showing {
    fn update(&mut self, context: &Context, rect: Rect) {
        self.document.show(context, rect);
        *self.areas.borrow_mut() = Areas {
            overlays: self.document.overlay_rects(WindowId::MAIN),
            claims: self.document.press_claims(WindowId::MAIN),
            keeps_focus: self.document.press_keeps_focus(WindowId::MAIN),
        };
    }
}

impl BeuiSurface {
    /// Shows the document `build` makes on the surface `id`, `size` pixels, at `raster` pixels a
    /// point, as `over` says.
    pub fn new(
        root: &BeuiRoot,
        id: u32,
        size: (u32, u32),
        raster: f32,
        wake: impl Fn() + Send + Sync + 'static,
        build: impl FnOnce() -> beui_host::primitives::Root,
    ) -> Result<Self, String> {
        Self::over(root, id, Canvas::whole(id, size, raster), wake, build)
    }

    /// Shows the document `build` makes on the surfaces `canvas` names. Input reaches it by the
    /// surface `id`, which its layer names and which is all of it (`layer`). `wake` is
    /// called on any thread when the document wants a frame, such as when one of its async memos
    /// is woken: the root wakes itself, and so its host. Its first frame is due at once.
    pub fn over(
        root: &BeuiRoot,
        id: u32,
        canvas: Canvas,
        wake: impl Fn() + Send + Sync + 'static,
        build: impl FnOnce() -> beui_host::primitives::Root,
    ) -> Result<Self, String> {
        let (width, height) = canvas.size;
        let parts = canvas.parts.iter().copied().map(DrawnPart::new).collect();
        let drawn = Rc::new(Drawn {
            size: Cell::new(canvas.size),
            parts: RefCell::new(parts),
            hidden: Cell::new(false),
            failed: RefCell::default(),
        });
        let context = Context::new(SkrifaFonts::new(root.0.fonts.clone()));
        // Built at the host's time, so a timer the document starts counts from it.
        root.pin(&context);
        let document = beui_host::native::build(build);
        let areas = Rc::<RefCell<Areas>>::default();
        let mut runner = Runner::new(
            context,
            Box::new(Showing {
                document,
                areas: Rc::clone(&areas),
            }),
        );
        runner.windows()[0].reports.resized(width, height);
        runner.windows()[0].reports.scaled(canvas.raster);
        // The host's preferences are the system's, as a platform's are to a program.
        runner.windows()[0]
            .reports
            .system_preferences(root.0.preferences.get().into());
        // It has the keyboard only once the root's router gives it (`Input::Focus`): two of the
        // root's surfaces may each have a field focused, as the lock screens of two displays do.
        runner.push(Incoming::points(be_lib_ui_types::Input::Focus(false)));
        let woken = Arc::new(AtomicBool::new(false));
        let waking = Arc::clone(&woken);
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let waker = Arc::clone(&wake);
        root.0
            .surfaces
            .borrow_mut()
            .push((Arc::downgrade(&woken), Arc::clone(&wake)));
        let renderer: Box<dyn Renderer> = match &root.0.gpu {
            Some(gpu) => Box::new(OwnRenderer {
                gpu: gpu.clone(),
                context: runner.context().clone(),
                drawn: Rc::clone(&drawn),
                pending: None,
            }),
            // It paints, and draws nothing: the surface never presents.
            None => Box::new(NoRenderer::new(width, height)),
        };
        runner
            .start(
                Loaded {
                    renderer,
                    fonts: None,
                },
                Setup::new(Waker::new(move || {
                    waking.store(true, Ordering::Release);
                    waker();
                })),
            )
            .map_err(|error| error.to_string())?;
        let surface = Self {
            root: root.clone(),
            runner,
            drawn,
            id,
            canvas,
            safe_area: Sides::ZERO,
            woken,
            wake,
            due: Some(Due::Now),
            areas,
            serial: NEXT_SERIAL.replace(NEXT_SERIAL.get() + 1),
            tabbed_past: None,
            unheard_keys: Vec::new(),
        };
        surface.describe_parts();
        Ok(surface)
    }

    /// The tree of each surface it is drawn on, with what changed of it since this was last asked:
    /// an AccessKit update in the surface's pixels (its root scaled from the document's points),
    /// with beui's ids, which the root grafts into the tree it hands its host
    /// (`Embedding::describe`).
    pub fn take_descriptions(&mut self) -> Vec<OwnTree> {
        let mut parts = self.drawn.parts.borrow_mut();
        let trees = parts.iter_mut().map(|part| OwnTree {
            surface: part.surface.id(),
            serial: self.serial,
            updates: std::mem::take(&mut part.described),
        });
        trees.collect()
    }

    /// Has the document describe itself in a tree for each surface it is drawn on.
    fn describe_parts(&self) {
        let parts = self.drawn.parts.borrow();
        let shown = parts.iter().map(|part| (part.number(), part.shows.area));
        self.runner
            .context()
            .accessibility()
            .set_parts(shown.collect());
    }

    /// Does an assistive technology's action on a node of its document, in beui's ids, as a
    /// window's platform hands beui one, at its next frame, which is due at once.
    pub fn act(&mut self, request: beui_core::accesskit::ActionRequest) {
        self.runner.accessibility_action(request);
        self.due = Some(Due::Now);
        (self.wake)();
    }

    /// The actions of its document that answer where its focus is, for the root's palette.
    pub fn actions(&self) -> Vec<ActionInfo> {
        let groups = self.runner.context().actions().every_document_action();
        let actions = groups.into_iter().flat_map(|group| group.actions);
        actions.filter(|action| action.live).collect()
    }

    /// Runs its document's action `id` at its next frame, which is due at once.
    pub fn run_action(&mut self, id: String) {
        self.runner.context().actions().request(id);
        self.due = Some(Due::Now);
        (self.wake)();
    }

    /// What the root tells of it each frame it shows it in (`Embedding::own_surfaces`).
    pub fn told(&self) -> OwnShown {
        let areas = self.areas.borrow();
        let (claims, keeps) = (areas.claims.iter(), areas.keeps_focus.iter());
        OwnShown {
            surface: self.id,
            serial: self.serial,
            handles_back: self.requests().handles_back,
            presses: PressAreas {
                claims: claims
                    .map(|(modifiers, rect)| (*modifiers, self.pixels(*rect)))
                    .collect(),
                keeps_focus: keeps.map(|rect| self.pixels(*rect)).collect(),
            },
        }
    }

    /// The surface's id, which its layers name as `Surface::Root`.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// The surface's size, in pixels, and its pixels a point.
    pub fn size(&self) -> ((u32, u32), f32) {
        (self.canvas.size, self.canvas.raster)
    }

    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    /// Makes the surface `size` pixels at `raster` pixels a point, as `show_on` does.
    pub fn resize(&mut self, size: (u32, u32), raster: f32) {
        self.show_on(Canvas::whole(self.id, size, raster));
    }

    /// Draws the document on the surfaces `canvas` names from now on: one it was on already is
    /// configured afresh if its size changed, showing its last frame until the document draws it
    /// anew at its next frame, which is due at once.
    pub fn show_on(&mut self, canvas: Canvas) {
        let mut parts = self.drawn.parts.borrow_mut();
        let mut held = std::mem::take(&mut *parts);
        parts.extend(canvas.parts.iter().map(|shows| {
            let at = held
                .iter()
                .position(|part| part.shows.surface == shows.surface);
            let Some(at) = at else {
                return DrawnPart::new(*shows);
            };
            let mut part = held.swap_remove(at);
            if part.shows != *shows {
                part.shows = *shows;
                part.surface.resize(shows.size());
                part.stale = true;
            }
            part
        }));
        drop(parts);
        self.drawn.size.set(canvas.size);
        let reports = &self.runner.windows()[0].reports;
        reports.resized(canvas.size.0, canvas.size.1);
        reports.scaled(canvas.raster);
        self.canvas = canvas;
        self.describe_parts();
        self.due = Some(Due::Now);
    }

    /// Whether the root shows it from now on, as it does until this says otherwise: while it does
    /// not, the document runs on and draws nothing, and its surfaces hold no texture. Answers
    /// whether it is shown again, its next frame being due at once: until that is run, the
    /// surfaces show nothing.
    pub fn show(&mut self, shown: bool) -> bool {
        if self.drawn.hidden.replace(!shown) != shown {
            return false;
        }
        for part in &mut *self.drawn.parts.borrow_mut() {
            part.clear();
            part.stale = shown;
        }
        if shown {
            self.due = Some(Due::Now);
        }
        shown
    }

    /// Keeps the document clear of `area` at each side, in points, of the window it fills
    /// (`frame-request.windows`' safe area): what takes it reaches into it, as a scroll does.
    pub fn set_safe_area(&mut self, area: Sides) {
        if std::mem::replace(&mut self.safe_area, area) != area {
            self.due = Some(Due::Now);
        }
    }

    /// Hands the document what the root's router delivered to this surface, ignoring what is
    /// for any other: each input in the surface's pixels, as the router answers it, becomes
    /// the document's in its points. Its next frame is due at once.
    pub fn input(&mut self, deliveries: &[Delivery]) {
        let id = self.id();
        for delivery in deliveries {
            if delivery.surface != Surface::Root(id) {
                continue;
            }
            let input = delivery.input.clone().scaled(1.0 / self.canvas.raster);
            let at = delivery
                .time
                .map(|time| self.root.0.epoch + Duration::from_nanos(time));
            self.runner.push(Incoming::points(input).at(at));
            self.due = Some(Due::Now);
        }
    }

    /// The frame clock's time the document wants its next frame at: at once once it heard
    /// input, was resized or woken; after a while while it animates, waits to repaint or runs a
    /// timer; none while it waits for nothing.
    pub fn next(&self) -> Option<Duration> {
        match self.woken.load(Ordering::Acquire) {
            true => Some(Duration::ZERO),
            false => self.due.map(|due| match due {
                Due::Now => Duration::ZERO,
                Due::At(time) | Due::After(time) => time,
            }),
        }
    }

    /// Whether the document wants a frame by the root's frame clock's time (`BeuiRoot::time`).
    pub fn wants_frame(&self) -> bool {
        let time = self.root.time();
        self.woken.load(Ordering::Acquire)
            || self.due.is_some_and(|due| match due {
                Due::Now => true,
                Due::At(at) => at <= time,
                Due::After(drawn) => drawn < time,
            })
    }

    /// Runs a frame of the document at the root's frame clock's time, if it wants one by then,
    /// and if it changed, draws it and presents the surface. One that cannot be drawn is tried
    /// again shortly after: a display's surface may be lost and come back.
    pub fn frame(&mut self) {
        if !self.wants_frame() {
            return;
        }
        self.woken.store(false, Ordering::Release);
        self.root.pin(self.runner.context());
        // The host's preferences are the system's, as a platform's are to a program.
        self.runner.windows()[0]
            .reports
            .system_preferences(self.root.0.preferences.get().into());
        let mut window = Window {
            paste_shortcut: self.root.0.paste_shortcut.get(),
            share_sheet: self.root.0.share_sheet.get(),
        };
        let raster = self.canvas.raster;
        let safe_area = SafeArea {
            left: self.safe_area.left * raster,
            top: self.safe_area.top * raster,
            right: self.safe_area.right * raster,
            bottom: self.safe_area.bottom * raster,
        };
        let frame = self.runner.frame(&mut window, safe_area);
        self.runner.present();
        if let Some(past) = self.requests().tabbed_past {
            self.tabbed_past = Some(past);
        }
        let unheard = self.requests().unheard_keys.clone();
        self.unheard_keys.extend(unheard);
        self.keep_descriptions();
        if let Some(failure) = self.runner.failure() {
            panic!("a surface of the root's own stopped: {failure}");
        }
        self.root.ask_fallbacks();
        let time = self.root.time();
        let wait = frame.and_then(|frame| frame.wait());
        let wait = match self.drawn.failed.borrow().is_some() {
            true => Some(wait.map_or(REDRAW, |wait| wait.min(REDRAW))),
            false => wait,
        };
        let animates = self.runner.output().is_some_and(|output| output.animating);
        self.due = wait.map(|wait| match wait.is_zero() && animates {
            true => Due::After(time),
            false => Due::At(time + wait),
        });
    }

    /// Keeps what the frame just run changed of each surface's tree.
    fn keep_descriptions(&mut self) {
        let Some(output) = self.runner.output() else {
            return;
        };
        let mut parts = self.drawn.parts.borrow_mut();
        for part in &mut *parts {
            let CanvasPart { area, raster, .. } = part.shows;
            let (width, height) = part.shows.size();
            let to_surface = HostTransform {
                origin: Pos2::ZERO,
                scale: Vec2::splat(raster),
            };
            part.described.extend(output.escaped_accessibility_tree(
                part.number(),
                vec2(width as f32, height as f32),
                to_surface.point(area.min),
                to_surface,
            ));
        }
    }

    /// Runs `change` in the document, as its own code runs, at the host's frame clock's time the
    /// root was handed last, so it may set the signals the document reads: what the root tells it from outside, such as its host's notices. Its
    /// next frame is due at once, and the root is woken for it. An answer that arrives before that
    /// frame's `set_clock` runs at the last time handed over, so a timer it starts can fire up to one
    /// frame early.
    pub fn enter<R>(&mut self, change: impl FnOnce() -> R) -> R {
        // At the host's time now, as the document's own code runs in a frame: a timer `change`
        // starts counts from it, not from the document's last frame.
        self.root.pin(self.runner.context());
        let program: &mut dyn Any = self.runner.program_mut();
        let showing = program
            .downcast_mut::<Showing>()
            .expect("a root's surface runs only the program that shows its document");
        let changed = beui_core::current::enter(&mut showing.document, change);
        self.due = Some(Due::Now);
        self.woken.store(true, Ordering::Release);
        (self.wake)();
        changed
    }

    /// Where the document's overlays (its toasts, popups and dialogs, with any scrim one lays
    /// over the rest) took the pointer in its last frame, in the surface's pixels: as a layer's
    /// hit area (be-lib-layers' `LayerInput::hit`), what shows only overlays over a clear
    /// document is hit only there, and what lies under it takes the rest. Nowhere before it drew
    /// or while it shows none.
    pub fn overlay_area(&self) -> Area {
        let rects: Vec<Rect> = self
            .areas
            .borrow()
            .overlays
            .iter()
            .map(|rect| self.pixels(*rect))
            .collect();
        match rects.is_empty() {
            true => Area::Nowhere,
            false => Area::Region(rects),
        }
    }

    /// `rect` of the document in the surface's pixels.
    fn pixels(&self, rect: Rect) -> Rect {
        let pixels = |at: Pos2| Pos2::ZERO + at.to_vec2() * self.canvas.raster;
        Rect::from_min_max(pixels(rect.min), pixels(rect.max))
    }

    /// The input method's area in the window `layer` shows the surface in, in its points: where
    /// the document's focused field edits, as its last frame asked, which the root hands its
    /// host as `frame-done`'s `ime` while `layer` has the focus. None while no field edits text.
    pub fn ime(&self, layer: &Layer) -> Option<ImeArea> {
        let area = self.runner.windows()[0].state.requests.ime.clone()?;
        Some(be_sdk_root::ime_in_window(area, self.canvas.raster, layer))
    }

    /// Makes Tab hand on at the ends of the document rather than wrap
    /// (`DocumentInput::set_tab_hands_on`), for a surface shown beside the root's others and its
    /// apps' that does not keep the keyboard while open, as a dialog does.
    pub fn hand_tab_on(&mut self) {
        self.showing().document.input().set_tab_hands_on(true);
    }

    /// The end of its document Tab went past in a frame since this was last asked, as that
    /// frame's window requests said: the root moves the keyboard on (`Embedding::tab_on`).
    pub fn take_tabbed_past(&mut self) -> Option<TabEnd> {
        self.tabbed_past.take()
    }

    /// The chords pressed in it since this was last asked that nothing in its document took.
    pub fn take_unheard_keys(&mut self) -> Vec<be_lib_ui_types::KeyChord> {
        std::mem::take(&mut self.unheard_keys)
    }

    /// Focuses the document's first Tab stop, or its last from `TabEnd::Last`, as Tab or
    /// Shift+Tab into it from the surface before or after it does. Whether it has a stop to
    /// focus. Its next frame is due at once.
    pub fn tab_into(&mut self, from: TabEnd) -> bool {
        let showing = self.showing();
        let focused = beui_core::current::enter(&mut showing.document, || {
            beui_core::current::with_document(|document| document.tab_into(from))
        });
        self.due = Some(Due::Now);
        self.woken.store(true, Ordering::Release);
        (self.wake)();
        focused
    }

    fn showing(&mut self) -> &mut Showing {
        let program: &mut dyn Any = self.runner.program_mut();
        program
            .downcast_mut::<Showing>()
            .expect("a root's surface runs only the program that shows its document")
    }

    /// What its last frame asked of its window: the cursor, the formats its focus takes a paste
    /// in, the chords it takes ahead of what it shows of others (`KeyAt::Window`'s `capture`).
    pub fn requests(&self) -> &be_lib_ui_types::WindowRequests {
        &self.runner.windows()[0].state.requests
    }

    /// Reads the document as its last frame laid it out.
    pub fn read<R>(&mut self, read: impl FnOnce(&beui_core::document::Document) -> R) -> R {
        read(&self.showing().document)
    }

    /// The layer `id` showing the whole surface with its top left at `origin` in its window's
    /// points. It takes input over all of it.
    pub fn layer(&self, id: LayerId, origin: Pos2) -> Layer {
        let whole = OwnSurface::new(self.id, self.canvas.size);
        let mut layer = whole.layer(id, origin, self.canvas.raster);
        layer.keeps_finger = self.requests().keeps_finger;
        layer
    }

    /// Has the root's host draw the document's `effect` (`Document::effect_panes`) in its window,
    /// or none.
    pub fn host_effect(&mut self, effect: Option<&'static str>) {
        let windows = self.runner.context().windows();
        if windows.hosted_effect(WindowId::MAIN) != effect {
            windows.set_hosted_effect(WindowId::MAIN, effect);
            self.due = Some(Due::Now);
        }
    }

    /// The panes of the effect of the document's last frame, in the surface's pixels: slabs of them,
    /// both bottom first, each with how many of the nodes `placed` it lies over. A slab is of one of
    /// the document's layers, over what is placed in those beneath, with what is placed in its own on
    /// it, but for a pane drawn over some of that, as a bar floating over a page is, which is of
    /// another slab over the last of those.
    pub fn slabs(
        &mut self,
        placed: impl FnOnce(&beui_core::document::Document) -> Vec<NodeId>,
    ) -> Vec<(usize, EffectSlab)> {
        let raster = self.canvas.raster;
        let Some(effect) = self
            .runner
            .context()
            .windows()
            .hosted_effect(WindowId::MAIN)
        else {
            return Vec::new();
        };
        self.read(|document| {
            let (mut nodes, panes): (Vec<NodeId>, Vec<EffectPane>) =
                document.effect_panes(WindowId::MAIN).into_iter().unzip();
            if panes.is_empty() {
                return Vec::new();
            }
            nodes.extend(placed(document));
            let place = |node: &NodeId| document.node_rect(*node).unwrap_or(Rect::NOTHING);
            let mut orders = document.paint_orders(&nodes);
            let below = orders.split_off(panes.len()).into_iter();
            let below: Vec<(Vec<usize>, Rect)> =
                below.zip(nodes[panes.len()..].iter().map(place)).collect();
            let mut panes: Vec<Piece> = (nodes.iter().zip(orders))
                .zip(panes)
                .map(|((node, order), pane)| Piece {
                    // Without how far it reaches past its edges.
                    own: pane.rect.intersect(place(node)).shrink(OVERLAP),
                    order,
                    pane: pane.scaled(raster),
                    slab: (0, 0, 0),
                })
                .collect();
            stack(&mut panes, below);
            panes.sort_by_key(|piece| piece.slab);
            let runs = panes.chunk_by(|piece, next| piece.slab == next.slab);
            runs.map(|run| {
                let slab = EffectSlab {
                    effect: effect.to_owned(),
                    panes: run.iter().map(|piece| piece.pane.clone()).collect(),
                };
                (run[0].slab.0, slab)
            })
            .collect()
        })
    }

    /// What the document painted in its last frame on each surface it is drawn on, by its id, in
    /// its pixels, as beui-paint-format keeps a painting: what the host's tests compare. None
    /// before it drew.
    pub fn paintings(&self) -> Vec<(u64, Painting)> {
        let output = self.runner.output();
        let Some(output) = output.and_then(|output| output.window(WindowId::MAIN)) else {
            return Vec::new();
        };
        let background: Color32 = output.window.appearance.clear_color.into();
        let parts = self.canvas.parts.iter();
        parts
            .filter_map(|part| {
                let CanvasPart { area, raster, .. } = *part;
                let mut output = Rescaled::default().output(output, raster, self.runner.context());
                let within = Group::Transform {
                    offset: -area.min.to_vec2(),
                    scale: 1.0,
                };
                let layers = output.layers.iter();
                let layers = layers.filter(|layer| layer.bounds().intersects(area));
                let layers = Drawing::Group(within, layers.cloned().collect());
                output.layers = Rc::new(vec![layers]);
                let painting = painting(&output, area.size(), raster, background, Punches::Erase);
                Some((u64::from(part.surface), painting.ok()?))
            })
            .collect()
    }
}

/// How long after a frame that could not be drawn it is tried again.
const REDRAW: Duration = Duration::from_millis(500);

/// Draws the document's window into the surface: beui's wgpu renderer on the root's device, as
/// be-sdk-beui-platform draws an app's screens.
struct OwnRenderer {
    gpu: Gpu,
    context: Context,
    drawn: Rc<Drawn>,
    /// The output the next present draws.
    pending: Option<(WindowOutput, Color32)>,
}

/// The format of a root's own surfaces: sRGB-encoded values in a plain format, as an app's
/// screens hold them.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl DrawnPart {
    /// Lets go of what it drew, and of what it draws with: it is drawn whole next.
    fn clear(&mut self) {
        self.surface.clear();
        self.renderer = None;
        self.look = None;
        self.shown.clear();
    }

    /// Whether it draws all of its part whatever changed, over `background`.
    fn fresh(&self, background: Color32) -> bool {
        self.stale || self.look != Some((self.shows.raster, background))
    }

    /// What of its part `output` changed, `Some(None)` for all of it and none for nothing, which
    /// it draws nothing for.
    fn changed(&self, output: &WindowOutput, background: Color32) -> Option<Option<Region>> {
        if self.fresh(background) {
            return Some(None);
        }
        let damage = output
            .damaged()
            .map(|damage| damage.clipped(self.shows.area));
        damage
            .is_none_or(|damage| !damage.is_empty())
            .then_some(damage)
    }

    /// Draws its part of `output` and presents it, if it changed.
    fn draw(
        &mut self,
        gpu: &Gpu,
        context: &Context,
        output: &WindowOutput,
        background: Color32,
    ) -> Result<(), String> {
        // Only where this frame damaged it, over what is shown (`Renderer::draw_onto`), as an
        // app's screens are: a root's own surface fills the window, and drawing it whole each
        // frame redrew the window for a tab's drag.
        let Some(unmoved) = self.changed(output, background) else {
            return Ok(());
        };
        let CanvasPart {
            area,
            raster: scale,
            ..
        } = self.shows;
        // One that shows nothing, as the surface of a menu that is closed, holds no texture.
        let mut layers = output.layers.iter();
        if background == Color32::TRANSPARENT
            && !layers.any(|layer| layer.bounds().intersects(area))
        {
            self.clear();
            return Ok(());
        }
        let fresh = self.fresh(background);
        self.look = Some((scale, background));
        let Gpu {
            device,
            queue,
            lost,
        } = gpu;
        let surface = &self.surface;
        let (width, height) = surface.size();
        let texture = be_wasm_gpu_guest::texture(surface.acquire()?)?;
        let behind = self
            .shown
            .behind(&texture, surface.age())
            .filter(|_| !fresh);
        let renderer = self.renderer.get_or_insert_with(|| {
            beui_renderer_wgpu::Renderer::new(&Resources::shared(device, FORMAT, lost))
        });
        let screen = vec2(width as f32, height as f32);
        let origin = area.min.to_vec2() * scale;
        renderer.set_origin(vec2(origin.x.round(), origin.y.round()));
        let shift = output.moved().filter(|moved| {
            !output.damage.is_empty()
                && moved.whole_pixels(scale)
                && area.contains_rect(moved.from.union(moved.to()))
        });
        let region = match (&behind, shift) {
            (None, _) => None,
            (Some(_), Some(_)) => Some(output.damage),
            (Some(_), None) => unmoved,
        };
        let repaint = Repaint::Region {
            region: region.map_or(Region::from(area), |region| region.clipped(area)),
            background,
        };
        let changed = renderer.draw_onto(
            device,
            queue,
            &self.rescaled.output(output, scale, context),
            (screen, scale),
            repaint,
            &texture,
            behind.as_ref().map(|behind| beui_renderer_wgpu::Behind {
                shown: &behind.shown,
                lacks: &behind.lacks,
            }),
            shift,
        );
        surface.present(changed.as_deref());
        self.shown.presented(texture, changed.as_deref());
        Ok(())
    }
}

impl Renderer for OwnRenderer {
    fn info(&self) -> RendererInfo {
        RendererInfo { rows: Vec::new() }
    }

    /// Its surfaces were sized with the document (`BeuiSurface::show_on`).
    fn resize(&mut self, _width: u32, _height: u32) {}

    fn physical(&self) -> Option<Vec2> {
        let (width, height) = self.drawn.size.get();
        Some(vec2(width as f32, height as f32))
    }

    fn prepare(&mut self, output: &WindowOutput, _scale: f32, background: Color32) -> bool {
        if self.drawn.hidden.get() {
            return false;
        }
        let mut parts = self.drawn.parts.borrow_mut();
        if !output.changed && !parts.iter().any(|part| part.stale) {
            return false;
        }
        // An output prepared and never drawn damaged what this one may not: the surfaces are
        // drawn whole.
        if self.pending.is_some() {
            parts.iter_mut().for_each(|part| part.stale = true);
        }
        self.pending = Some((output.clone(), background));
        true
    }

    /// An unseen frame (`Runner::set_occluded`): its damage is not kept, so the next drawn
    /// frame draws the surfaces whole.
    fn note(&mut self, output: &WindowOutput, scale: f32, background: Color32) {
        for part in &mut *self.drawn.parts.borrow_mut() {
            part.stale = true;
        }
        self.prepare(output, scale, background);
    }

    fn present(&mut self, _background: Color32) -> bool {
        let Some((output, background)) = self.pending.take() else {
            return false;
        };
        let failed_before = self.drawn.failed.take();
        for part in &mut *self.drawn.parts.borrow_mut() {
            // An output kept for a stale surface alone changed nothing of the others.
            if !output.changed && !part.stale {
                continue;
            }
            let drawn = part.draw(&self.gpu, &self.context, &output, background);
            // What a failed draw left in the texture is unknown: drawn whole next.
            part.stale = drawn.is_err();
            if let Err(failure) = drawn {
                let failure = failure.to_string();
                if failed_before.as_ref() != Some(&failure) {
                    eprintln!("a surface of the root's could not be drawn: {failure}");
                }
                self.drawn.failed.replace(Some(failure));
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
