//! What a root's frame shows on the web: each layer of its frame in a canvas of the
//! page's, in `#layers` above the host's canvas, placed by its layer's transform, clip and opacity
//! and stacked by its place in the list (`canvas_style`). The root's own surfaces
//! draw into theirs on the page's gpu shim (`Root::show_surface`, `paint`), and each screen of an
//! app it spawned shows the pictures that app's worker takes of its presents
//! (`Root::show_app_surface`), drawn as the frame that took each present in shows its layers
//! (`Root::take_pictures`). They are `Canvases`: a canvas whose layer leaves the
//! list stays hidden while its app holds its surface (`Root::holds_app_surface`). The root loads
//! asynchronously (`load`), and its frames answer once its children did (`frame`).

use beui::primitives::Drawing;
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap, HashSet},
    rc::Rc,
    time::Instant,
};

use super::canvases::{CanvasPlacement, Canvases, DrawsCanvases};
use be_lib_layers::{Layer, LayerList, Surface};
use be_lib_window_system::window::Readiness;
use be_wasm_root_api::{FrameDone, FrameRequest};
use be_wasm_root_host::Root;
use beui::reactive::*;
use wasm_bindgen::JsCast;

use super::{SHOWN, WindowRoot};

/// What a canvas shows: a surface of the root's own, or a screen or anchored view of an app it
/// spawned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Root(u32),
    App {
        instance: u64,
        surface: u32,
        anchored: bool,
    },
}

impl Key {
    /// What a canvas shows of `surface`, if one does: program windows run only natively, a layer
    /// of no surface shows its fill alone, and a page draws no effects (`Root::effects`).
    fn of(surface: Surface) -> Option<Self> {
        let (instance, surface, anchored) = match surface {
            Surface::Root(surface) => return Some(Self::Root(surface)),
            Surface::Screen { instance, surface } => (instance, surface, false),
            Surface::Anchored { instance, surface } => (instance, surface, true),
            Surface::Host(_) | Surface::Fill => return None,
        };
        Some(Self::App {
            instance,
            surface,
            anchored,
        })
    }
}

/// A canvas of the page's showing an app's surface: the pictures of its presents are drawn into
/// it at the host's present (`Surfaces::show`).
struct AppCanvas {
    instance: u64,
    surface: u32,
    canvas: web_sys::HtmlCanvasElement,
    context: web_sys::ImageBitmapRenderingContext,
}

/// The root, drawing into the canvases of its frame: its own surfaces on the page's gpu shim, and
/// the pictures its apps' workers take of their screens and anchored views (`apps`).
struct Drawer<'a> {
    root: &'a Root,
    apps: &'a RefCell<HashMap<u32, AppCanvas>>,
}

impl DrawsCanvases for Drawer<'_> {
    type Surface = Key;

    fn show(&self, id: u32, canvas: &web_sys::HtmlCanvasElement, key: Key) -> Result<(), String> {
        match key {
            Key::Root(surface) => {
                self.root
                    .show_surface(id, &super::canvases::offscreen(canvas)?, surface);
                Ok(())
            }
            Key::App {
                instance, surface, ..
            } => {
                let context = canvas
                    .get_context("bitmaprenderer")
                    .ok()
                    .flatten()
                    .and_then(|context| context.dyn_into().ok())
                    .ok_or("an app's canvas has no bitmap renderer")?;
                self.root.show_app_surface(id, instance, surface)?;
                self.apps.borrow_mut().insert(
                    id,
                    AppCanvas {
                        instance,
                        surface,
                        canvas: canvas.clone(),
                        context,
                    },
                );
                Ok(())
            }
        }
    }

    /// A canvas of an app's stays its own: it shows another surface of the same app's, of the
    /// same kind, since its `data-kind` (`kind`) is set only as it is made, and keeps what it
    /// shows until a picture of the new surface is drawn into it.
    fn retarget(&self, id: u32, from: Key, to: Key) -> Option<Result<(), String>> {
        match (from, to) {
            (
                Key::App {
                    instance, anchored, ..
                },
                Key::App {
                    instance: to,
                    surface,
                    anchored: kind,
                },
            ) if instance == to && anchored == kind => {
                if let Some(app) = self.apps.borrow_mut().get_mut(&id) {
                    app.surface = surface;
                }
                Some(self.root.show_app_surface(id, instance, surface))
            }
            _ => None,
        }
    }

    fn forget(&self, id: u32, key: Key) {
        match key {
            Key::Root(_) => self.root.forget_surface(id),
            Key::App { instance, .. } => {
                self.apps.borrow_mut().remove(&id);
                self.root.forget_app_surface(id, instance);
            }
        }
    }

    /// An app's anchored view is an overlay.
    fn kind(&self, key: Key) -> &'static str {
        match key {
            Key::Root(_) => "root",
            Key::App {
                anchored: false, ..
            } => "screen",
            Key::App { anchored: true, .. } => "overlay",
        }
    }
}

/// The page's canvases for the root's frames, and the root as it loads and answers.
pub(super) struct Surfaces {
    /// What the host's canvas draws of the root's last frame: nothing, since its canvases show
    /// it, but drive's paintings of it (`Painted`).
    shown: Signal<Option<beui::native::Drawing>>,
    /// The colour the host's canvas shows under the root's.
    background: Signal<Option<[u8; 4]>>,
    /// What the page has to see of the root.
    ready: Signal<Readiness>,
    /// The layers of the last frame the page showed, which its paintings are placed by.
    drawn: Vec<Layer>,
    /// What the root's surfaces painted when drive last asked (`painted`), by key
    /// (`beui_root_painting::key`).
    paintings: Rc<RefCell<BTreeMap<u64, beui::native::painting::Painting>>>,
    /// The root once it loaded, or why it did not, until the host takes it.
    loaded: Rc<RefCell<Option<Result<Root, String>>>>,
    /// Whether the root is loading.
    loading: Cell<bool>,
    /// What the root answered a frame with after the host frame that asked for it.
    answered: Rc<RefCell<Option<Result<FrameDone, String>>>>,
    /// Whether the root rang between frames since the host last asked it for one (`on_wake`):
    /// something arrived for it after its frame ended (an app's answer to its `paintings`, a
    /// notice, an answer the host handed it), which only a step in its next frame takes in.
    rung: Rc<Cell<bool>>,
    /// Whether the host handed the root something (its windows' input) while no frame of its
    /// was being drawn, which it takes in only once its next frame begins (`handed`): a host
    /// frame that shows a frame the root answered after the one before begins none.
    handed: Cell<bool>,
    /// Above the host's canvas, which shows only the background, and passing every input through
    /// to it, which the root routes.
    canvases: Canvases<Key>,
    /// The fills of the frame's layers, each under its layer's canvas.
    fills: super::canvases::Fills,
    /// The canvases of those that show an app's surface, by id.
    apps: RefCell<HashMap<u32, AppCanvas>>,
    /// The screens of apps that could not be handed a canvas (an app that stopped), until their
    /// layers leave the list: none is made for them again each frame.
    refused: HashSet<Key>,
}

impl Surfaces {
    /// The document the host's canvas shows under the root's canvases: its background alone.
    pub(super) fn document(
        _desktop: bool,
        background: Option<[u8; 4]>,
    ) -> (beui::native::Document, Self) {
        let mut shown = None;
        let document = beui_host::native::build(|| {
            let drawing = create_signal(None::<beui::native::Drawing>);
            let background = create_signal(background);
            let ready = create_signal(Readiness::Nothing);
            shown = Some((drawing, background, ready));
            view! {
                <WindowRoot title="be-host" background ready>
                    <Drawing
                        @test_id={SHOWN}
                        draw={move || beui::native::draw_gpu(drawing.get())}
                    />
                </WindowRoot>
            }
        });
        let (shown, background, ready) =
            shown.expect("the drawing's signals are made while the document is built");
        let surfaces = Self {
            shown,
            background,
            ready,
            drawn: Vec::new(),
            paintings: Rc::default(),
            loaded: Rc::default(),
            loading: Cell::default(),
            answered: Rc::default(),
            rung: Rc::default(),
            handed: Cell::default(),
            canvases: Canvases::default(),
            fills: super::canvases::Fills::default(),
            apps: RefCell::default(),
            refused: HashSet::default(),
        };
        (document, surfaces)
    }

    /// Gives the page's window the background the root asks of it.
    pub(super) fn set_backgrounds(
        &self,
        asked: &[be_wasm_root_api::AskedOfWindow],
        document: &mut beui::native::Document,
    ) {
        for asked in asked.iter().filter(|asked| asked.window.is_none()) {
            super::set_background(self.background, asked, document);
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

    /// The displays the root's windows may open on (`frame-request.displays`): none, as the page
    /// is on no display of its own.
    pub(super) fn displays(&self) -> Vec<be_wasm_root_api::Display> {
        Vec::new()
    }

    /// Starts loading the root whose module is `root` among the page's files, waking the host once
    /// it has. It holds what it does natively (`be_host_root::root_holds`), its instances'
    /// directories under `granted` in the origin private file system, apart from be-host's own
    /// files. It starts the apps `warm_apps` ahead of their first use, and from what it had this
    /// browser keep for it (`kept`).
    pub(super) fn load(
        &mut self,
        root: String,
        granted: std::path::PathBuf,
        device: be_wasm_root_api::Device,
        arguments: be_host_root::Arguments,
        warm_apps: Vec<String>,
        kept: Vec<u8>,
        waker: be_lib_window_system::app::Waker,
    ) {
        let loaded = Rc::clone(&self.loaded);
        let rung = Rc::clone(&self.rung);
        self.loading.set(true);
        wasm_bindgen_futures::spawn_local(async move {
            let root = Root::load(&root, be_host_root::root_holds(granted))
                .await
                // A page delivers Ctrl+V as a paste, from the browser's paste event.
                .map(|root| {
                    root.with_fonts(be_host_root::root_fonts())
                        .with_paste_shortcut(true)
                        .with_device(device)
                        .with_arguments(arguments.given, arguments.secret.map(Into::into))
                        .with_warm_apps(warm_apps)
                        .with_kept(kept)
                });
            if let Ok(root) = &root {
                let waker = waker.clone();
                root.on_wake(move || {
                    rung.set(true);
                    waker.wake();
                });
            }
            *loaded.borrow_mut() = Some(root);
            waker.wake();
        });
    }

    /// The root once it loaded, or why it did not, the first time it is asked after.
    pub(super) fn loaded(&self) -> Option<Result<Root, String>> {
        let loaded = self.loaded.borrow_mut().take();
        if loaded.is_some() {
            self.loading.set(false);
        }
        loaded
    }

    /// What the root owes the host now beside what its frames say: its load, the frame it is
    /// drawing, or one it answered that the host has yet to show.
    pub(super) fn busy(&self, root: Option<&Root>) -> Option<&'static str> {
        if self.loading.get() {
            return Some("is loading");
        }
        if self.answered.borrow().is_some() {
            return Some("answered a frame the host has not shown yet");
        }
        if self.owes_step(root) {
            return Some("has yet to take in what the host handed it");
        }
        root.is_some_and(Root::drawing)
            .then_some("draws a frame its children have not answered yet")
    }

    /// What the root answered for a frame: one it answered after the host frame that asked for
    /// it, else the frame asked for `request` now, if it answers at once. None while it draws,
    /// which wakes the host once it answers.
    pub(super) fn frame(
        &mut self,
        root: &Root,
        request: FrameRequest,
        deadline: Instant,
        waker: Option<be_lib_window_system::app::Waker>,
    ) -> Option<Result<FrameDone, String>> {
        if let Some(done) = self.answered.borrow_mut().take() {
            return Some(done);
        }
        // What rang before this frame, this frame takes in.
        self.rung.set(false);
        let answered = Rc::clone(&self.answered);
        // A frame answered inline is shown by this host frame: only one answered after it wakes
        // the host, or each frame the root answers at once would ask for another.
        let asking = Rc::new(Cell::new(true));
        let inline = Rc::clone(&asking);
        let began = root.frame(request, deadline, move |done| {
            *answered.borrow_mut() = Some(done);
            if !inline.get()
                && let Some(waker) = waker
            {
                waker.wake();
            }
        });
        asking.set(false);
        // A frame that began stepped the root with everything handed to it.
        if began {
            self.handed.set(false);
        }
        self.answered.borrow_mut().take()
    }

    /// The host handed the root something (`Root::input`, `act`, `drag_files`): taken in with
    /// the frame being drawn, if one is, or else only once the next begins.
    pub(super) fn handed(&self, root: &Root) {
        if !root.drawing() {
            self.handed.set(true);
        }
    }

    /// Whether what the host handed the root waits for its next frame to begin (`handed`),
    /// which the host asks for at once.
    pub(super) fn owes_step(&self, root: Option<&Root>) -> bool {
        self.handed.get() && root.is_some_and(|root| !root.drawing())
    }

    /// Whether the root rang since the host last asked it for a frame: the host asks for
    /// another, since the wake that rang came while the host showed the frame the root answered
    /// last, and asked for none (`frame`), and with no frame the root is never stepped.
    pub(super) fn rung(&self) -> bool {
        self.rung.get()
    }

    /// Keeps what the root's surfaces painted, as drive asked (`take_paintings`), for the
    /// window's paintings, which place each where the last frame's layer shows it (`Painted`).
    pub(super) fn painted(&mut self, app: &str, painted: Vec<u8>) {
        *self.paintings.borrow_mut() = beui_root_painting::decode(app, &painted);
    }

    /// Shows each layer of `list` in the host's one window, which the list names as none, in a
    /// canvas of its own, placed and stacked by the list; a canvas whose layer left the list
    /// stays hidden while its app holds its surface, and otherwise leaves the page. Then draws
    /// the root's own surfaces into theirs.
    pub(super) fn show(
        &mut self,
        root: &Root,
        list: LayerList,
        context: &beui::native::Context,
        document: &mut beui::native::Document,
    ) -> Result<(), String> {
        // CSS pixels a point, as be-host places its apps' screens.
        let scale = context.pixels_per_point() / context.native_pixels_per_point();
        let mut refused = HashSet::new();
        let layers: Vec<_> = list
            .windows
            .into_iter()
            .filter(|window| window.window.is_none())
            .flat_map(|window| window.layers)
            .collect();
        // The surfaces of its apps the list names though it shows them not: the last frames the
        // root keeps of views hidden while their apps draw them anew (be-sdk-root's
        // `Embedded::kept_layers`), and the first ones of a session on its way (be-root's
        // `Arrival`), whose canvases stay hidden, as natively their textures stay.
        let unshown: Vec<Key> = layers
            .iter()
            .filter(|layer| !layer.shown)
            .filter_map(|layer| Key::of(layer.surface))
            .collect();
        let kept: HashSet<(u64, u32)> = unshown
            .iter()
            .filter_map(|key| match key {
                Key::App {
                    instance, surface, ..
                } => Some((*instance, *surface)),
                Key::Root(_) => None,
            })
            .collect();
        let layers: Vec<Layer> = layers.into_iter().filter(|layer| layer.shown).collect();
        // drive's paintings of the frame place the root's where these layers show them.
        if layers != self.drawn {
            self.drawn.clone_from(&layers);
            // Nothing to draw (`()`): only a painting.
            let drawing = beui::native::Drawing::painted(
                (),
                Rc::new(Painted {
                    layers: layers.clone(),
                    paintings: Rc::clone(&self.paintings),
                }),
            );
            let shown = self.shown;
            beui::native::enter(document, || shown.set(Some(drawing)));
        }
        // Each layer's fill stacks just under its canvas: two places in the stack for each.
        let fills = layers
            .iter()
            .enumerate()
            .filter_map(|(order, layer)| {
                let style = super::canvases::fill_style(layer, scale, 2 * order)?;
                Some((layer.id, style))
            })
            .collect();
        self.fills.place(fills)?;
        let layers = layers.into_iter();
        let mut placements = Vec::new();
        for (order, layer) in layers.enumerate() {
            let Some(key) = Key::of(layer.surface) else {
                continue;
            };
            let Some(style) = super::canvases::canvas_style(&layer, scale, 2 * order + 1) else {
                continue;
            };
            if self.refused.contains(&key) {
                refused.insert(key);
                continue;
            }
            placements.push(CanvasPlacement {
                layer: layer.id,
                surface: key,
                style,
            });
        }
        let retained = |key| match key {
            Key::App {
                instance, surface, ..
            } => kept.contains(&(instance, surface)) || root.holds_app_surface(instance, surface),
            // The root's own surfaces draw on the page's gpu shim, which paints a canvas made anew
            // with what its surface last showed as it paints (`paint`, below), where an app's
            // canvas made anew shows its surface only from the next picture of it. One the list
            // names is kept all the same: the browser may show what is painted a frame late.
            Key::Root(_) => unshown.contains(&key),
        };
        let drawer = Drawer {
            root,
            apps: &self.apps,
        };
        for (key, why) in self.canvases.place(&drawer, placements, retained) {
            match key {
                // An app that stopped, which the list names until the root hears so, shows
                // nothing; the root's own surfaces must show.
                Key::App { .. } => {
                    refused.insert(key);
                }
                Key::Root(_) => return Err(why),
            }
        }
        if self.ready.get_untracked() != Readiness::Ready {
            self.canvases.keep(&drawer, &unshown);
        }
        self.refused = refused;
        // What the apps presented that the root took in for this frame shows with its layers, in
        // the same task, so the page never shows a present under a layout from before it or the
        // reverse: their workers draw into no canvas of the page's.
        let apps = self.apps.borrow();
        for (instance, picture) in root.take_pictures() {
            let Some(app) = apps
                .values()
                .find(|app| (app.instance, app.surface) == (instance, picture.surface))
            else {
                continue;
            };
            // The canvas keeps its natural size, the picture's, which its style places
            // (`canvas_style`).
            if app.canvas.width() != picture.bitmap.width() {
                app.canvas.set_width(picture.bitmap.width());
            }
            if app.canvas.height() != picture.bitmap.height() {
                app.canvas.set_height(picture.bitmap.height());
            }
            app.context.transfer_from_image_bitmap(&picture.bitmap);
        }
        drop(apps);
        root.paint().map(|_| ())
    }

    /// Takes every canvas off the page, as the root stops.
    pub(super) fn clear(&mut self, root: Option<&Root>) {
        let drawer = root.map(|root| Drawer {
            root,
            apps: &self.apps,
        });
        self.canvases.clear(drawer.as_ref());
        self.fills.clear();
        self.apps.borrow_mut().clear();
    }
}

/// What drive's paintings of the window show of the root's last frame: each of its surfaces'
/// paintings where its layer shows it (`beui_root_painting::compose`). It draws nothing itself: the page's
/// canvases show the frame.
struct Painted {
    layers: Vec<Layer>,
    paintings: Rc<RefCell<BTreeMap<u64, beui::native::painting::Painting>>>,
}

impl beui::native::painting::Paints for Painted {
    fn painting(&self, _rect: beui::Rect) -> Option<beui::native::painting::Painting> {
        let paintings = self.paintings.borrow();
        // A layer with nothing painted yet still shows its fill.
        let painted: Vec<(Layer, Option<Cow<'_, beui::native::painting::Painting>>)> = self
            .layers
            .iter()
            .filter_map(|layer| {
                let painting = beui_root_painting::key(layer).and_then(|key| paintings.get(&key));
                (painting.is_some() || layer.fill.is_some())
                    .then(|| (layer.clone(), painting.map(Cow::Borrowed)))
            })
            .collect();
        Some(beui_root_painting::compose(&painted, super::painting::kept))
    }
}

/// Tells the page that the host settled for the first time (host.js's `beSettled`): it asked for
/// every file a start needs, so its build can be the one kept for starting without a network
/// (`web/sw.js`).
pub(super) fn settled() {
    let settled = web_sys::js_sys::Reflect::get(&web_sys::js_sys::global(), &"beSettled".into());
    if let Some(settled) = settled
        .ok()
        .and_then(|settled| settled.dyn_into::<web_sys::js_sys::Function>().ok())
    {
        let _ = settled.call0(&wasm_bindgen::JsValue::UNDEFINED);
    }
}
