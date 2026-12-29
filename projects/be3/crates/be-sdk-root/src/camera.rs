//! The camera of each pan-and-zoom editor the root shows with a frame of its own (a canvas in a
//! tab, or a joined dock's tab holding its content) (projects/be3/guides/pan_and_zoom.md, Who owns the camera;
//! projects/be3/decisions/a_roots_camera_is_the_host_camera_for_its_editors.md). It is the root's: the editor
//! asks it to move (`shell-message.change-view`, which its app sends the root as it sends
//! everything it tells the shell), the gestures over its content move it (the wheel, Ctrl and
//! the wheel, a pinch, a middle drag or a drag with Space held, and the editor's own
//! `pan-drag`), and it keeps a fit the editor declares followed until something moves it. Each
//! change tells the editor the part of its world it shows, at the camera's scale
//! (`editor-shown.view-frame`, `Embedded::set_view`).
//!
//! A gesture is the camera's only over its content: its area less the floating chrome its
//! editor reports (`frame-report.floating`), as be-host's `gesture_area` is, so a wheel over
//! the editor's sidebar scrolls the sidebar. It reads the pointer where the window has it,
//! whichever layer the router handed the input to, so a gesture over a child it places is
//! anchored where the pointer is over the camera's own content.
//!
//! A child placed by a parent (a card on a canvas, or one taking its placer's frame) keeps no
//! camera, as under be-host: its view follows its place (`Children`).

use std::collections::HashMap;
use std::time::Duration;

use be_lib_geometry::{CanvasView, Pos2, Rect, Vec2};
use be_lib_layers::{Layer, LayerId, Surface};
use be_lib_motion::zoom::{Glide, PinchHold, zoomed};
use be_lib_ui_types::input::{
    Input, Key, Modifiers, PenPhase, PointerButton, ScrollDelta, Tapping, TouchId, TouchPhase,
    TouchpadGesture,
};
use be_sdk_api::{EditorInstanceId, FitArea, ViewChange, ViewFrame, ViewTarget};
use be_wasm_stack_api::PanMode;

use crate::Delivery;
use crate::changes::changed;
use crate::embedded::preferences;
use be_lib_ui_types::input::{SCROLL_LINE, SCROLL_PAGE};

/// How long the first frame of a camera's way counts as: it has none before it to count from.
const MOTION_FRAME: Duration = Duration::from_micros(16_667);
/// How far a camera zooms out and in, as be-host's camera does.
const MIN_ZOOM: f32 = 1.0 / 64.0;
const MAX_ZOOM: f32 = 32.0;
/// How near where it goes a camera counts as there, in points: it does not glide so little.
const STILL: f32 = 0.01;
/// How much a point of Ctrl and the wheel zooms, as be-host's camera does.
const WHEEL_ZOOM: f32 = 0.002;
/// How many moves an editor's asks keep while no camera takes them, as be-host's
/// `HeldChanges` keeps.
const KEPT_MOVES: usize = 16;

/// What a camera is kept for, as a settle says: the editor and the screen holding its content.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CameraSpec {
    /// The handle of the app's instance, and the editor.
    pub instance: u64,
    pub editor: EditorInstanceId,
    /// The block it shows, whose camera is remembered while the root runs, so the block reopens
    /// where the person left it, as be-host remembers it.
    pub block: Option<uuid::Uuid>,
    /// The layers of the children its views place, any number of levels deep: the gestures over
    /// them move this camera.
    pub covers: Vec<LayerId>,
    /// The pan-and-zoom editors of the children its views place, any number of levels deep,
    /// which keep no camera of their own: what they ask of one moves this camera, as be-host's
    /// `CameraOwner` moves the nearest camera above a placed child.
    pub placed: Vec<PlacedPanner>,
    /// The screens of the children that take input where they are placed, any number of levels deep,
    /// each before those of its own children.
    pub taking: Vec<TakingScreen>,
    /// The layer showing the screen that holds its content.
    pub layer: LayerId,
    /// Where its content shows in that screen, in the screen's points.
    pub area: Rect,
    /// Where a gesture is over its content: `area`, on beneath what draws over the screen's edges.
    pub reach: Rect,
    /// Where the screen's floating chrome (dock bars) takes input, in its points: no gesture
    /// over it is the camera's.
    pub floating: Vec<Rect>,
    /// Where the screen has surfaces that a finger draws on only while canvas touch is on, in its
    /// points: with it off, a finger that lands there does nothing.
    pub drawn_on: Vec<Rect>,
    /// Which gestures move it, as the editor's manifest says.
    pub pan: PanMode,
    /// The pixels per point the screen is painted at: the router hands a layer its input in
    /// those.
    pub raster: f32,
    /// The size its content wants, as it last told the shell.
    pub intrinsic: Option<Vec2>,
}

/// A screen of a child that takes input where it is placed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TakingScreen {
    pub layer: LayerId,
    /// The pixels per point it is painted at.
    pub raster: f32,
    /// Whether it hears the fingers that tap: it has the content of the child that holds the frame,
    /// or of the one that holds that one's.
    pub tapped: bool,
    /// As `CameraSpec::drawn_on`, in its own points.
    pub drawn_on: Vec<Rect>,
}

/// A pan-and-zoom editor a camera's editor places, which keeps no camera of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlacedPanner {
    /// The handle of its app's instance, and the editor.
    pub instance: u64,
    pub editor: EditorInstanceId,
    /// The layer showing its main view, and the pixels per point it is painted at: the points
    /// its asks name are its view's.
    pub layer: LayerId,
    pub raster: f32,
    /// Which gestures it reads: one that pans with one finger hands the camera its presses.
    pub pan: PanMode,
}

impl CameraSpec {
    /// Whether a finger that `target` hears land, at `heard` in its pixels and `at` in the camera's
    /// points, is where one draws only while canvas touch is on: in a child that takes input, where
    /// that says so of itself, and else wherever the editor draws, over what it only shows too.
    fn draws(&self, target: LayerId, heard: Pos2, at: Pos2) -> bool {
        let taking = self.taking.iter().find(|taking| taking.layer == target);
        let (drawn_on, at) = match taking {
            Some(taking) => {
                let at = Pos2::ZERO + heard.to_vec2() / taking.raster.max(f32::EPSILON);
                (&taking.drawn_on, at)
            }
            None => (&self.drawn_on, at),
        };
        drawn_on.iter().any(|rect| rect.contains(at))
    }
}

thread_local! {
    /// Where each camera looks after the last settle moved it, by its editor (its app's
    /// instance and the editor), with its zoom (`looking`).
    static LOOKING: std::cell::RefCell<HashMap<(u64, EditorInstanceId), (Rect, f32)>> =
        std::cell::RefCell::new(HashMap::new());
}

/// Where the camera of `editor` (its app's instance and the editor) looks, with its zoom, as the
/// last settle left it: a child taking its frame that follows its view is placed through it
/// (`through`) from the view its editor laid it out against, as be-host maps it (`view_rect`),
/// so it moves in the frame the camera does rather than once its placer laid it out again.
pub(crate) fn looking(editor: (u64, EditorInstanceId)) -> Option<(Rect, f32)> {
    LOOKING.with_borrow(|looking| looking.get(&editor).copied())
}

/// `rect`, laid out against the view `laid` (its rect and scale), where the view `view` shows
/// it, as be-host's `through` maps it.
pub(crate) fn through(rect: Rect, laid: (Rect, f32), view: (Rect, f32)) -> Rect {
    if (laid.0.min, laid.1) == (view.0.min, view.1) {
        return rect;
    }
    let scale = view.1 / laid.1.max(f32::EPSILON);
    Rect::from_min_size(
        view.0.min + (rect.min - laid.0.min) * scale,
        rect.size() * scale,
    )
}

/// Where a camera looks: its zoom, and how far the content's centre is from its area's.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Viewport {
    zoom: f32,
    pan: Vec2,
    /// Whether anything moved it since it last fitted: it follows its fit until then.
    moved: bool,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Vec2::ZERO,
            moved: false,
        }
    }
}

/// The pointer a press or a drag is held by.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pointer {
    Mouse,
    Finger(TouchId),
}

/// A press the editor holds on its layer, which its `pan-drag` hands the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    pointer: Pointer,
    /// The layer it is held on, and its surface: they hear it cancelled once the camera takes
    /// it over.
    target: LayerId,
    surface: Surface,
    /// Where it went down and where it is now, in the camera's points.
    from: Pos2,
    at: Pos2,
    /// Where it is now in its layer's pixels, as the editor last heard it.
    heard: Pos2,
}

/// One editor's camera.
#[derive(Debug)]
struct Camera {
    spec: CameraSpec,
    /// Where it looks, or goes to while it glides.
    viewport: Viewport,
    /// Its way there from where it looked as an editor's command moved it.
    glide: Option<Glide>,
    /// Whether the person did anything since it first showed: until then its editor still opens,
    /// and what it asks for is there at once.
    used: bool,
    /// The fit the editor keeps (`view-change.keep-fitted`).
    fitted: Option<FitArea>,
    /// What the host was told last: the rect its content shows at, and the scale.
    told: Option<(Rect, f32)>,
    /// A pan under way, by the pointer holding it, from where it last was in the camera's
    /// points.
    dragging: Option<(Pointer, Pos2)>,
    /// A press the editor holds on its layer.
    pressed: Option<Press>,
    /// A touchpad pinch's spread when last heard, against when it began.
    pinch: f32,
    /// The fingers down on its content, in the order they landed: a second pinches it, and
    /// the two then pan and zoom it until fewer than two are left.
    fingers: Vec<Finger>,
    pinching: bool,
    /// The two fingers' zoom, held where they began, and where between them it is about: kept
    /// once they lift, while it catches up.
    hold: Option<(PinchHold, Pos2)>,
    tap: Tap,
}

/// What the fingers down on a camera's content do if they lift now.
#[derive(Clone, Copy, Debug, Default)]
struct Tap {
    tapping: Tapping,
    /// When the first landed.
    since: Duration,
    /// Where the camera looked then: it is back there once they tapped.
    looked: Viewport,
}

/// A finger down on a camera's content.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Finger {
    id: TouchId,
    /// Where it landed and where it is, in the camera's points.
    from: Pos2,
    at: Pos2,
    /// The layer that heard it land, and where it last heard it, in its pixels: none once the
    /// camera took it, so the layer heard nothing of it or heard it cancelled.
    heard: Option<(LayerId, Surface, Pos2)>,
}

impl Camera {
    fn new(spec: CameraSpec) -> Self {
        Self {
            spec,
            viewport: Viewport::default(),
            glide: None,
            used: false,
            fitted: None,
            told: None,
            dragging: None,
            pressed: None,
            pinch: 1.0,
            fingers: Vec::new(),
            pinching: false,
            hold: None,
            tap: Tap::default(),
        }
    }

    fn key(&self) -> (u64, EditorInstanceId) {
        (self.spec.instance, self.spec.editor)
    }

    /// The size of the world it shows: its area's, or more where the content wants more.
    fn content(&self) -> Vec2 {
        let size = self.spec.area.size().max(Vec2::splat(1.0));
        match self.spec.intrinsic {
            Some(intrinsic) => size.max(intrinsic),
            None => size,
        }
    }

    /// Where it goes: where its content's middle shows, from the area's, and its zoom.
    fn target(&self) -> CanvasView {
        CanvasView::new(Pos2::ZERO + self.viewport.pan, self.viewport.zoom)
    }

    /// Looks at `view`, as `target` says it.
    fn look(&mut self, view: CanvasView) {
        self.viewport = Viewport {
            zoom: view.scale,
            pan: view.origin.to_vec2(),
            moved: true,
        };
    }

    /// Where it looks now, on its way.
    fn view(&self) -> CanvasView {
        let to = self.target();
        self.glide.map_or(to, |glide| glide.at(to))
    }

    /// Where its content shows, in the screen's points, and its zoom.
    fn shown(&self) -> (Rect, f32) {
        let view = self.view();
        let middle = self.spec.area.center() + view.origin.to_vec2();
        let size = self.content() * view.scale;
        (Rect::from_min_size(middle - size * 0.5, size), view.scale)
    }

    /// Pans it, on its way too.
    fn pan(&mut self, by: Vec2) {
        self.viewport.pan += by;
        self.viewport.moved = true;
        if let Some(glide) = &mut self.glide {
            glide.pan(by);
        }
    }

    /// Stops it where it looks.
    fn stop(&mut self) {
        if self.glide.is_some() {
            self.look(self.view());
            self.glide = None;
        }
        self.hold = None;
    }

    /// Zooms by `factor` about `anchor`, in the screen's points, from where it looks.
    fn zoom(&mut self, factor: f32, anchor: Pos2) {
        let about = Pos2::ZERO + (anchor - self.spec.area.center());
        self.look(zoomed(self.view(), factor, about, (MIN_ZOOM, MAX_ZOOM)));
        self.glide = None;
    }

    /// Has it on its way from where it looks to where `aim` points it: there at once while its
    /// editor opens, or if the person wants no motion.
    fn glide(&mut self, aim: impl FnOnce(&mut Self)) {
        let from = self.view();
        self.hold = None;
        aim(self);
        let to = self.target();
        let glides = self.used
            && preferences().motion.animates()
            && ((to.scale / from.scale - 1.0).abs() > 1e-4
                || to.origin.distance(from.origin) > STILL);
        self.glide = glides.then(|| Glide::new(from));
    }

    /// Shows what it shows at `from` at `at`, both in the screen's points: glides there, zoomed
    /// to `zoom`, or moves there at the zoom it goes to.
    fn show(&mut self, from: Pos2, at: Pos2, zoom: Option<f32>) {
        let view = self.view();
        let scale = zoom.unwrap_or(self.viewport.zoom).clamp(MIN_ZOOM, MAX_ZOOM);
        let corner = self.spec.area.center().to_vec2();
        let origin = at - corner + (view.origin - (from - corner)) * (scale / view.scale);
        let to = CanvasView::new(origin, scale);
        match zoom {
            Some(_) => self.glide(|camera| camera.look(to)),
            None => self.look(to),
        }
    }

    /// Glides one step, by `factor` about the middle of its area, on from where it goes.
    fn glide_by(&mut self, factor: f32) {
        self.glide(|camera| {
            let to = camera.target();
            camera.look(zoomed(to, factor, Pos2::ZERO, (MIN_ZOOM, MAX_ZOOM)));
        });
    }

    /// `passed` since the last frame, which its glide goes on by, and the zoom its fingers hold.
    fn step(&mut self, passed: Duration) {
        if self.glide.as_mut().is_some_and(|glide| !glide.step(passed)) {
            self.glide = None;
        }
        if let Some((mut hold, about)) = self.hold {
            let factor = hold.step(passed);
            self.hold = Some((hold, about));
            if factor != 1.0 {
                self.zoom(factor, about);
            }
        }
    }

    /// Whether another frame moves it.
    fn moving(&self) -> bool {
        self.glide.is_some() || self.hold.is_some_and(|(hold, _)| hold.moving())
    }

    /// Fits what the editor keeps fitted, unless something moved it since.
    fn follow(&mut self) {
        let Some(area) = self.fitted.filter(|_| !self.viewport.moved) else {
            return;
        };
        let content = self.content();
        let (scale, centre) = area.fit(content, self.spec.area.size());
        self.viewport.zoom = scale.clamp(MIN_ZOOM, MAX_ZOOM);
        self.viewport.pan = (content * 0.5 - centre.to_vec2()) * self.viewport.zoom;
    }

    /// Hears what the editor asked of it, answering what the layer holding a press the editor
    /// hands it hears: the press cancelled, as be-host's camera cancels it when it takes over.
    fn hear(&mut self, change: ViewChange) -> Option<Delivery> {
        let mut cancel = None;
        match change {
            ViewChange::Pan(by) => self.pan(by),
            ViewChange::Zoom(factor) => self.glide_by(factor),
            ViewChange::Show(target) => {
                let (shown, zoom) = self.shown();
                let from = shown.min + target.world.to_vec2() * zoom;
                self.show(from, target.at, target.scale);
            }
            ViewChange::KeepFitted(area) => self.fitted = area,
            ViewChange::Fit => self.glide(|camera| {
                camera.viewport.moved = false;
                camera.follow();
            }),
            // Only an editor that pans with one finger hands its presses over, as under be-host.
            ViewChange::PanDrag if self.spec.pan == PanMode::OneFinger => {
                cancel = self.take_press(self.spec.layer);
            }
            ViewChange::PanDrag => {}
        }
        self.follow();
        cancel
    }

    /// Hears what `placed`, an editor its editor places and was last told `told`, asked of a
    /// camera: a pan, a zoom, a view of its own world, or its press handed over. A fit is the
    /// placed editor's own, which it asks as a view. `layer` answers each layer as the window was
    /// drawn last.
    fn hear_placed<'a>(
        &mut self,
        placed: PlacedPanner,
        told: Option<ViewFrame>,
        change: ViewChange,
        layer: &impl Fn(LayerId) -> Option<&'a Layer>,
    ) -> Option<Delivery> {
        let mut cancel = None;
        match change {
            ViewChange::Pan(by) => self.pan(by),
            ViewChange::Zoom(factor) => self.glide_by(factor),
            ViewChange::Show(target) => {
                // Its view's point where its layer shows it, in this camera's points.
                let at = |at: Pos2| {
                    let shown = layer(placed.layer)?;
                    let at = Pos2::new(at.x * placed.raster, at.y * placed.raster);
                    self.local(shown.transform.apply(at), layer(self.spec.layer)?)
                };
                if let Some(told) = told {
                    let from = told.view.min + target.world.to_vec2() * told.scale;
                    if let (Some(from), Some(to)) = (at(from), at(target.at)) {
                        let factor = self.view().scale / told.scale.max(f32::EPSILON);
                        self.show(from, to, target.scale.map(|scale| scale * factor));
                    }
                }
            }
            ViewChange::PanDrag if placed.pan == PanMode::OneFinger => {
                cancel = self.take_press(placed.layer);
            }
            ViewChange::PanDrag | ViewChange::KeepFitted(_) | ViewChange::Fit => {}
        }
        self.follow();
        cancel
    }

    /// Takes over the press held on `target`, if one is: it pans from then on until its
    /// release, and the layer hears it cancelled, as be-host's camera cancels it.
    fn take_press(&mut self, target: LayerId) -> Option<Delivery> {
        let press = self.pressed.take_if(|press| press.target == target)?;
        // A finger it takes over pans it alone, until a second pinches with it.
        if let Pointer::Finger(id) = press.pointer
            && let Some(finger) = self.fingers.iter_mut().find(|finger| finger.id == id)
        {
            finger.heard = None;
        }
        if press.at != press.from {
            self.pan(press.at - press.from);
        }
        self.dragging = Some((press.pointer, press.at));
        Some(Delivery {
            target: press.target,
            surface: press.surface,
            input: match press.pointer {
                Pointer::Mouse => Input::PointersCancelled,
                Pointer::Finger(id) => Input::Touch {
                    id,
                    phase: TouchPhase::Cancel,
                    pos: press.heard,
                    force: None,
                },
            },
            time: None,
            modifiers: Modifiers::NONE,
            over: None,
        })
    }

    /// What to tell the editor of the part of its world it shows, once it changed: its app's
    /// handle, the editor and its view.
    fn tell(&mut self) -> Option<(u64, EditorInstanceId, ViewFrame)> {
        let shown = self.shown();
        if self.told == Some(shown) {
            return None;
        }
        self.told = Some(shown);
        let (view, scale) = shown;
        Some((
            self.spec.instance,
            self.spec.editor,
            ViewFrame {
                view,
                scale,
                placed: false,
            },
        ))
    }

    /// The finger `id` landed at `at`: `heard` by the layer it landed on, or taken from it, while a
    /// pen is down if `writing`.
    fn landed(
        &mut self,
        id: TouchId,
        at: Pos2,
        heard: Option<(LayerId, Surface, Pos2)>,
        now: Duration,
        writing: bool,
    ) {
        if self.fingers.is_empty() {
            self.tap = Tap {
                tapping: Tapping::default(),
                since: now,
                looked: self.viewport,
            };
        }
        self.fingers.push(Finger {
            id,
            from: at,
            at,
            heard,
        });
        self.tap.tapping.landed(self.fingers.len());
        if writing {
            self.tap.tapping.spoil();
        }
    }

    /// `at`, in the window's points, in its screen's points, where its layer shows.
    fn local(&self, at: Pos2, layer: &Layer) -> Option<Pos2> {
        let raster = self.spec.raster.max(f32::EPSILON);
        let local = layer.local(at)?;
        Some(Pos2::new(local.x / raster, local.y / raster))
    }

    /// Whether a gesture at `at`, in its screen's points, is its: over its content and not over
    /// its editor's floating chrome, with gestures to read.
    fn grants(&self, at: Pos2) -> bool {
        self.spec.pan != PanMode::None
            && self.spec.reach.contains(at)
            && !self.spec.floating.iter().any(|rect| rect.contains(at))
    }
}

/// Where two fingers are between, and how far apart.
fn spread(fingers: &[Finger]) -> Option<(Pos2, f32)> {
    let [first, second, ..] = fingers else {
        return None;
    };
    let centre = Pos2::new(
        (first.at.x + second.at.x) * 0.5,
        (first.at.y + second.at.y) * 0.5,
    );
    Some((centre, first.at.distance(second.at)))
}

/// What an editor asked of its camera while none was kept for it (it was not shown yet), kept
/// until one is, compacted as be-host's `HeldChanges` keeps them: the latest `keep-fitted`, a
/// `fit`, which clears the moves before it, then a capped run of moves.
#[derive(Debug, Default)]
struct Held {
    keep_fitted: Option<Option<FitArea>>,
    fit: bool,
    moves: Vec<ViewChange>,
}

impl Held {
    fn hold(&mut self, change: ViewChange) {
        match change {
            ViewChange::KeepFitted(area) => self.keep_fitted = Some(area),
            ViewChange::Fit => {
                self.fit = true;
                self.moves.clear();
            }
            ViewChange::Show(ViewTarget { scale: Some(_), .. }) => {
                self.moves.clear();
                self.moves.push(change);
            }
            ViewChange::Pan(by) => match self.moves.last_mut() {
                Some(ViewChange::Pan(last)) => *last += by,
                _ => self.moves.push(change),
            },
            ViewChange::Zoom(factor) => match self.moves.last_mut() {
                Some(ViewChange::Zoom(last)) => *last *= factor,
                _ => self.moves.push(change),
            },
            ViewChange::Show(_) => self.moves.push(change),
            // A live gesture no camera follows is not replayed later.
            ViewChange::PanDrag => {}
        }
        if self.moves.len() > KEPT_MOVES {
            self.moves.remove(0);
        }
    }

    fn changes(self) -> impl Iterator<Item = ViewChange> {
        let keep = self.keep_fitted.map(ViewChange::KeepFitted);
        let fit = self.fit.then_some(ViewChange::Fit);
        keep.into_iter().chain(fit).chain(self.moves)
    }
}

/// The cameras of every editor shown with a frame of its own, and what the gestures over them
/// need of the input routed so far.
#[derive(Debug, Default)]
pub(crate) struct Cameras {
    cameras: Vec<Camera>,
    /// Where each block's camera looked when it last moved or was let go of.
    remembered: HashMap<uuid::Uuid, Viewport>,
    /// What editors asked of a camera not kept yet.
    held: HashMap<(u64, EditorInstanceId), Held>,
    /// The placed editors whose last move a camera took, with the view each had laid out with
    /// then: a view reaches it with its next screens and is laid out with its next frame, so a
    /// move it asks before it laid out with another (a reveal asked again) is dropped rather
    /// than moving its placer's camera twice.
    awaiting: HashMap<(u64, EditorInstanceId), Option<Rect>>,
    /// The views to tell editors since last taken (`take_placed`), each by its app's handle.
    placed: Vec<(u64, EditorInstanceId, ViewFrame)>,
    /// Whether Space is held: a drag over a camera's content pans it then.
    space: bool,
    /// Where the mouse pointer is in the main window, in its points: the wheel and a pinch read
    /// it.
    pointer: Option<Pos2>,
    /// The frame that last moved a camera on its way, while one is.
    stepped: Option<Duration>,
    /// The fingers that landed where one draws only while canvas touch is on, which was off:
    /// they do nothing until they lift.
    kept_off: Vec<TouchId>,
    /// Whether a pen is down: fingers with it are the hand that writes.
    writing: bool,
}

impl Cameras {
    /// Keeps a camera for each of `specs`, made as one first shows and let go of once it no
    /// longer does, hears what each editor asked of its camera (`changes`), keeping what one not
    /// kept yet asked until it is while its instance is among `live`, and tells the host of each
    /// that changed. Answers what the layers holding presses an editor handed its camera hear:
    /// the press cancelled.
    pub(crate) fn keep<'a>(
        &mut self,
        specs: Vec<CameraSpec>,
        changes: Vec<(u64, EditorInstanceId, ViewChange)>,
        live: &[u64],
        layer: impl Fn(LayerId) -> Option<&'a Layer>,
        laid: impl Fn(LayerId) -> Option<Rect>,
        told: impl Fn(u64, EditorInstanceId) -> Option<ViewFrame>,
    ) -> Vec<Delivery> {
        let mut kept = Vec::with_capacity(specs.len());
        for spec in specs {
            let mut camera = match self.cameras.iter().position(|camera| {
                (camera.spec.instance, camera.spec.editor) == (spec.instance, spec.editor)
            }) {
                Some(at) => self.cameras.swap_remove(at),
                None => {
                    let mut camera = Camera::new(spec.clone());
                    if let Some(viewport) = spec
                        .block
                        .and_then(|block| self.remembered.get(&block).copied())
                    {
                        camera.viewport = viewport;
                    }
                    camera
                }
            };
            camera.spec = spec;
            kept.push(camera);
        }
        for gone in std::mem::replace(&mut self.cameras, kept) {
            if let Some(block) = gone.spec.block {
                self.remembered.insert(block, gone.viewport);
            }
        }
        let mut cancels = Vec::new();
        // What an editor asked before a camera was kept for it goes first.
        let held: Vec<(u64, EditorInstanceId)> = self
            .held
            .keys()
            .copied()
            .filter(|key| self.owner(*key).is_some())
            .collect();
        for key in held {
            for change in self.held.remove(&key).into_iter().flat_map(Held::changes) {
                cancels.extend(self.route(key, change, &layer, &told));
            }
        }
        // What each placed editor laid out with now; its moves in this batch go through.
        let mut moving: HashMap<(u64, EditorInstanceId), Option<Rect>> = HashMap::new();
        for (instance, editor, change) in changes {
            let key = (instance, editor);
            match self.owner(key) {
                Some((_, Some(placed)))
                    if matches!(
                        change,
                        ViewChange::Pan(_) | ViewChange::Show(ViewTarget { scale: None, .. })
                    ) =>
                {
                    let now = laid(placed.layer);
                    // One that says no view it laid out with is not waited for.
                    let waiting = now.is_some()
                        && !moving.contains_key(&key)
                        && self.awaiting.get(&key).is_some_and(|then| *then == now);
                    if waiting {
                        continue;
                    }
                    let before = self.view_of(key);
                    cancels.extend(self.route(key, change, &layer, &told));
                    // Waited on only once it moved the camera: a pan of nothing changes no view
                    // the child would lay out with.
                    if self.view_of(key) != before {
                        moving.insert(key, now);
                    }
                }
                Some(_) => cancels.extend(self.route(key, change, &layer, &told)),
                None => self.held.entry(key).or_default().hold(change),
            }
        }
        self.awaiting.extend(moving);
        self.awaiting
            .retain(|(instance, _), _| live.contains(instance));
        self.held.retain(|(instance, _), _| live.contains(instance));
        self.settled();
        cancels
    }

    /// Follows each camera's fit and tells the editor of each that moved, remembering where it
    /// looks.
    fn settled(&mut self) {
        for camera in &mut self.cameras {
            camera.follow();
            if let Some(placed) = camera.tell() {
                if let Some(block) = camera.spec.block {
                    self.remembered.insert(block, camera.viewport);
                }
                self.placed.push(placed);
            }
        }
        let looks = self
            .cameras
            .iter()
            .map(|camera| (camera.key(), camera.shown()))
            .collect();
        if LOOKING.with_borrow(|looking| *looking != looks) {
            LOOKING.set(looks);
            changed();
        }
    }

    /// The camera what `key`'s editor asks of a camera goes to: its own, else that of the
    /// nearest editor placing it, and how it is placed there.
    fn owner(&self, key: (u64, EditorInstanceId)) -> Option<(usize, Option<PlacedPanner>)> {
        if let Some(own) = self.cameras.iter().position(|camera| camera.key() == key) {
            return Some((own, None));
        }
        let placing: Vec<(usize, PlacedPanner)> = self
            .cameras
            .iter()
            .enumerate()
            .filter_map(|(index, camera)| {
                let placed = camera
                    .spec
                    .placed
                    .iter()
                    .find(|placed| (placed.instance, placed.editor) == key)?;
                Some((index, *placed))
            })
            .collect();
        // The innermost: placed within none of the others.
        placing
            .iter()
            .find(|(index, _)| {
                let covers = &self.cameras[*index].spec.covers;
                !placing
                    .iter()
                    .any(|(other, _)| covers.contains(&self.cameras[*other].spec.layer))
            })
            .map(|(index, placed)| (*index, Some(*placed)))
    }

    /// What the camera `key`'s editor asks of (`owner`) shows: the rect its content shows at, and
    /// its zoom.
    fn view_of(&self, key: (u64, EditorInstanceId)) -> Option<(Rect, f32)> {
        let (index, _) = self.owner(key)?;
        Some(self.cameras[index].shown())
    }

    /// Forgets the presses the cameras hold on their editors' layers: one handed on to a child
    /// promoted under it (`handoff`) is the child's, not theirs to hand to a `pan-drag`.
    pub(crate) fn forget_presses(&mut self) {
        for camera in &mut self.cameras {
            camera.pressed = None;
        }
    }

    /// Moves the camera `key`'s editor asks of (`owner`) as it asked.
    fn route<'a>(
        &mut self,
        key: (u64, EditorInstanceId),
        change: ViewChange,
        layer: &impl Fn(LayerId) -> Option<&'a Layer>,
        told: &impl Fn(u64, EditorInstanceId) -> Option<ViewFrame>,
    ) -> Option<Delivery> {
        let (index, placed) = self.owner(key)?;
        let camera = &mut self.cameras[index];
        match placed {
            None => camera.hear(change),
            Some(placed) => camera.hear_placed(placed, told(key.0, key.1), change, layer),
        }
    }

    /// The views to tell editors since last taken, in order.
    pub(crate) fn take_placed(&mut self) -> Vec<(u64, EditorInstanceId, ViewFrame)> {
        std::mem::take(&mut self.placed)
    }

    /// The camera the pointer at `at`, in the window's points, gestures over through a delivery
    /// to `target`: the outermost of those whose layer is or places `target`, whose content
    /// the pointer is over.
    fn claimant<'a>(
        &self,
        target: LayerId,
        at: Option<Pos2>,
        layer: &impl Fn(LayerId) -> Option<&'a Layer>,
    ) -> Option<(usize, Pos2)> {
        let at = at?;
        let over: Vec<(usize, Pos2)> = self
            .cameras
            .iter()
            .enumerate()
            .filter(|(_, camera)| {
                camera.spec.layer == target || camera.spec.covers.contains(&target)
            })
            .filter_map(|(index, camera)| {
                let local = camera.local(at, layer(camera.spec.layer)?)?;
                camera.grants(local).then_some((index, local))
            })
            .collect();
        over.iter()
            .find(|(index, _)| {
                let layer = self.cameras[*index].spec.layer;
                !over
                    .iter()
                    .any(|(other, _)| self.cameras[*other].spec.covers.contains(&layer))
            })
            .copied()
    }

    /// The person did something: what an editor asks of its camera from now on is glided to.
    pub(crate) fn used(&mut self) {
        for camera in &mut self.cameras {
            camera.used = true;
        }
    }

    /// Takes the gestures over a camera's content out of `routed`, the deliveries the main
    /// window's input `raw` made, and moves the camera: the editor never hears them, as under
    /// be-host, where they are the host's. `layer` answers each layer as the window was drawn
    /// last.
    pub(crate) fn gestures<'a>(
        &mut self,
        raw: &Input,
        routed: Vec<Delivery>,
        layer: impl Fn(LayerId) -> Option<&'a Layer>,
    ) -> Vec<Delivery> {
        let touch = match raw {
            Input::PointerMoved(at) | Input::PointerButton { pos: at, .. } => {
                self.pointer = Some(*at);
                None
            }
            Input::Touch { pos, .. } => Some(*pos),
            _ => None,
        };
        // Where the input is in the window: a finger's own, else the mouse's.
        let at = touch.or(self.pointer);
        // A pointer that left the window, or a window that lost the focus, ends what it held,
        // since its release may never come.
        match raw {
            Input::PointerLeft => self.let_go(false),
            Input::Focus(false) | Input::PointersCancelled => self.let_go(true),
            Input::Pen { phase, .. } => match phase {
                PenPhase::Down(_) => {
                    self.writing = true;
                    for camera in &mut self.cameras {
                        camera.tap.tapping.spoil();
                    }
                }
                PenPhase::Up(_) | PenPhase::Gone => self.writing = false,
                PenPhase::Move => {}
            },
            _ => {}
        }
        let key = matches!(raw, Input::Key(stroke) if stroke.pressed);
        if key || crate::presses(raw).is_some() {
            self.used();
        }
        let mut out = Vec::with_capacity(routed.len());
        let mut moved = false;
        for delivery in routed {
            match &delivery.input {
                Input::Key(stroke) if stroke.key == Some(Key::Space) && !stroke.repeat => {
                    self.space = stroke.pressed;
                }
                Input::Focus(false) => self.space = false,
                _ => {}
            }
            let pointer = match &delivery.input {
                Input::PointerMoved(_) | Input::PointerButton { .. } => Some(Pointer::Mouse),
                Input::Touch { id, .. } => Some(Pointer::Finger(*id)),
                _ => None,
            };
            // A pan under way takes what its pointer does, wherever the router sends it.
            if let Some(camera) = self.cameras.iter_mut().find(|camera| {
                camera
                    .dragging
                    .is_some_and(|(held, _)| Some(held) == pointer)
            }) {
                let now = at.and_then(|at| camera.local(at, layer(camera.spec.layer)?));
                let ended = match &delivery.input {
                    Input::PointerButton { pressed, .. } => !*pressed,
                    Input::Touch { phase, .. } => {
                        matches!(phase, TouchPhase::End | TouchPhase::Cancel)
                    }
                    _ => false,
                };
                if let (Some((held, from)), Some(now)) = (camera.dragging, now) {
                    if now != from {
                        camera.pan(now - from);
                        moved = true;
                    }
                    camera.dragging = Some((held, now));
                    if let Pointer::Finger(id) = held
                        && let Some(finger) = camera.fingers.iter_mut().find(|held| held.id == id)
                    {
                        finger.at = now;
                        camera.tap.tapping.moved(finger.from, now);
                    }
                }
                if ended && let Some((Pointer::Finger(id), _)) = camera.dragging.take() {
                    camera.fingers.retain(|finger| finger.id != id);
                }
                continue;
            }
            // Two fingers on a camera's content pinch it: the layers that heard them land hear
            // them cancelled.
            if let Input::Touch { id, phase, pos, .. } = delivery.input {
                // The router hands on a finger that landed earlier with the one landing now,
                // from where it is itself.
                let at = match raw {
                    Input::Touch { id: raw, .. } if *raw == id => at,
                    _ => layer(delivery.target).map(|layer| layer.transform.apply(pos)),
                };
                match self.touched(&delivery, id, phase, pos, at, &layer) {
                    Touched::Taken { hears, moved: by } => {
                        out.extend(hears);
                        moved |= by;
                        continue;
                    }
                    Touched::Heard => {}
                }
            }
            // A press the editor holds on its own layer, which its `pan-drag` hands the camera.
            self.note_press(&delivery, at, &layer);
            let Some((index, local)) = self.claimant(delivery.target, at, &layer) else {
                out.push(delivery);
                continue;
            };
            let camera = &mut self.cameras[index];
            let raster = camera.spec.raster.max(f32::EPSILON);
            let taken = match &delivery.input {
                Input::Scroll(delta) => {
                    let by = match *delta {
                        ScrollDelta::Pixels(by) => by / raster,
                        ScrollDelta::Lines(by) => by * SCROLL_LINE,
                        ScrollDelta::Pages(by) => by * SCROLL_PAGE,
                    };
                    match delivery.modifiers.ctrl && by.y != 0.0 {
                        true => camera.zoom((by.y * WHEEL_ZOOM).exp(), local),
                        false => camera.pan(by),
                    }
                    true
                }
                Input::Zoom(factor) => {
                    camera.zoom(*factor, local);
                    true
                }
                Input::Touchpad(TouchpadGesture::PinchBegan(_)) => {
                    camera.pinch = 1.0;
                    true
                }
                Input::Touchpad(TouchpadGesture::Pinched { delta, scale, .. }) => {
                    let factor = scale / camera.pinch.max(f32::EPSILON);
                    camera.pinch = *scale;
                    camera.zoom(factor, local);
                    camera.pan(*delta / raster);
                    true
                }
                Input::Touchpad(TouchpadGesture::PinchEnded(_)) => true,
                Input::PointerButton {
                    button,
                    pressed: true,
                    ..
                } if *button == PointerButton::Middle
                    || (*button == PointerButton::Primary && self.space) =>
                {
                    // The editor heard no press: the camera holds none of its.
                    camera.pressed = None;
                    camera.dragging = Some((Pointer::Mouse, local));
                    true
                }
                _ => false,
            };
            if taken {
                moved = true;
                camera.follow();
            } else {
                out.push(delivery);
            }
        }
        if moved {
            self.settled();
        }
        out
    }

    /// Follows the finger `id` on the cameras' content as `delivery` says it landed, moved or
    /// lifted (`phase`, at `pos` in the layer's pixels and `at` in the window's points): a
    /// second finger on one camera's content makes the two pinch it.
    fn touched<'a>(
        &mut self,
        delivery: &Delivery,
        id: TouchId,
        phase: TouchPhase,
        pos: Pos2,
        at: Option<Pos2>,
        layer: &impl Fn(LayerId) -> Option<&'a Layer>,
    ) -> Touched {
        let nothing = Touched::Taken {
            hears: Vec::new(),
            moved: false,
        };
        if self.kept_off.contains(&id) && phase != TouchPhase::Start {
            if phase != TouchPhase::Move {
                self.kept_off.retain(|kept| *kept != id);
            }
            return nothing;
        }
        let time = delivery.time.map_or_else(crate::now, Duration::from_nanos);
        let held = self
            .cameras
            .iter()
            .position(|camera| camera.fingers.iter().any(|finger| finger.id == id));
        let Some(index) = held else {
            // A finger landing on a camera's content.
            if phase != TouchPhase::Start {
                return Touched::Heard;
            }
            let Some((index, local)) = self.claimant(delivery.target, at, layer) else {
                return Touched::Heard;
            };
            let camera = &mut self.cameras[index];
            if !preferences().canvas_touch.reaches()
                && camera.spec.draws(delivery.target, pos, local)
            {
                if !self.kept_off.contains(&id) {
                    self.kept_off.push(id);
                }
                return nothing;
            }
            if camera.pinching {
                // Another two fingers than those that began hold the zoom anew.
                if camera.fingers.len() == 1 {
                    camera.hold = None;
                }
                camera.landed(id, local, None, time, self.writing);
                return nothing;
            }
            // A finger that lands stops it where it looks.
            camera.stop();
            if camera.fingers.is_empty() {
                let heard = (delivery.target, delivery.surface, pos);
                camera.landed(id, local, Some(heard), time, self.writing);
                return Touched::Heard;
            }
            // The second: the two pinch it from now on, and what heard the first hears it
            // cancelled, as be-host's gesture area takes it.
            camera.landed(id, local, None, time, self.writing);
            camera.pinching = true;
            camera.pressed = None;
            camera.dragging = None;
            let hears = camera
                .fingers
                .iter_mut()
                .filter_map(|finger| {
                    let (target, surface, heard) = finger.heard.take()?;
                    Some(Delivery {
                        target,
                        surface,
                        input: Input::Touch {
                            id: finger.id,
                            phase: TouchPhase::Cancel,
                            pos: heard,
                            force: None,
                        },
                        time: None,
                        modifiers: Modifiers::NONE,
                        over: None,
                    })
                })
                .collect();
            return Touched::Taken {
                hears,
                moved: false,
            };
        };
        let camera = &mut self.cameras[index];
        let now = at.and_then(|at| camera.local(at, layer(camera.spec.layer)?));
        let before = spread(&camera.fingers);
        match phase {
            TouchPhase::Start | TouchPhase::Move => {
                if let (Some(finger), Some(now)) = (
                    camera.fingers.iter_mut().find(|finger| finger.id == id),
                    now,
                ) {
                    finger.at = now;
                    camera.tap.tapping.moved(finger.from, now);
                    if let Some(heard) = finger.heard.as_mut() {
                        heard.2 = pos;
                    }
                }
            }
            TouchPhase::End | TouchPhase::Cancel => {
                camera.fingers.retain(|finger| finger.id != id);
                if phase == TouchPhase::Cancel {
                    camera.tap.tapping.spoil();
                }
            }
        }
        if !camera.pinching {
            return Touched::Heard;
        }
        let mut moved = false;
        if let (Some((from, apart)), Some((to, _)), false) = (
            before,
            spread(&camera.fingers),
            matches!(phase, TouchPhase::End | TouchPhase::Cancel),
        ) {
            if to != from {
                camera.pan(to - from);
                moved = true;
            }
            let zoom = camera.viewport.zoom;
            camera.hold.get_or_insert_with(|| {
                let room = (MIN_ZOOM / zoom, MAX_ZOOM / zoom);
                (PinchHold::new(apart, room), to)
            });
        } else if camera.fingers.len() >= 2 && spread(&camera.fingers) != before {
            // So do the two of three that stay.
            camera.hold = None;
        }
        // A finger left after a pinch stays the camera's until it lifts.
        let mut hears = Vec::new();
        if camera.fingers.is_empty() {
            camera.pinching = false;
            let Tap {
                tapping,
                since,
                looked,
            } = camera.tap;
            // The innermost undoes, as by Ctrl+Z.
            let taking = camera.spec.taking.iter().rev();
            let mut tapped = taking.filter(|taking| taking.tapped);
            if let Some(fingers) = tapping.lifted(time.saturating_sub(since))
                && let Some(shown) = tapped
                    .find_map(|tapped| layer(tapped.layer))
                    .or_else(|| layer(camera.spec.layer))
            {
                moved |= camera.viewport != looked;
                camera.viewport = looked;
                camera.hold = None;
                hears.push(Delivery {
                    target: shown.id,
                    surface: shown.surface,
                    input: Input::FingerTap(fingers as u32),
                    time: delivery.time,
                    modifiers: Modifiers::NONE,
                    over: None,
                });
            }
        }
        if moved {
            camera.follow();
        }
        Touched::Taken { hears, moved }
    }

    /// Zooms the cameras two fingers pinch, once every finger the input moved is where it went.
    pub(crate) fn read_pinches(&mut self) {
        let mut moved = false;
        for camera in &mut self.cameras {
            let (Some((mut hold, _)), Some((about, apart))) =
                (camera.hold, spread(&camera.fingers))
            else {
                continue;
            };
            let mut factor = hold.moved(apart);
            if !preferences().motion.animates() {
                factor *= hold.finish();
            }
            camera.hold = Some((hold, about));
            if factor != 1.0 {
                camera.zoom(factor, about);
                moved = true;
            }
        }
        if moved {
            self.settled();
        }
    }

    /// A frame `now` starts: the cameras on their way go on.
    pub(crate) fn step(&mut self, now: Duration) {
        let moving = self.moving();
        for camera in &mut self.cameras {
            camera.step(match self.stepped {
                Some(last) => now.saturating_sub(last),
                // The frame before it may be long ago.
                None => MOTION_FRAME,
            });
        }
        self.stepped = self.moving().then_some(now);
        if moving {
            self.settled();
        }
    }

    /// Whether another frame moves a camera.
    pub(crate) fn moving(&self) -> bool {
        self.cameras.iter().any(Camera::moving)
    }

    /// Ends the mouse's pans, and with `all` every pointer's and the fingers' pinches.
    pub(crate) fn let_go(&mut self, all: bool) {
        if all {
            self.kept_off.clear();
            self.writing = false;
        }
        for camera in &mut self.cameras {
            if camera
                .dragging
                .is_some_and(|(pointer, _)| all || pointer == Pointer::Mouse)
            {
                camera.dragging = None;
            }
            if all {
                camera.pressed = None;
                camera.fingers.clear();
                camera.pinching = false;
            }
        }
    }

    /// The finger `id` carries something between surfaces from now on: it is on its own, and no
    /// other pinches with it.
    pub(crate) fn forget_finger(&mut self, id: TouchId) {
        for camera in &mut self.cameras {
            if camera.fingers.iter().any(|finger| finger.id == id) {
                camera.tap.tapping.spoil();
            }
            camera.fingers.retain(|finger| finger.id != id);
            camera
                .pressed
                .take_if(|press| press.pointer == Pointer::Finger(id));
        }
    }

    /// Keeps track of a press an editor holds on the layer its camera shows, as `delivery`
    /// starts, moves or ends it.
    fn note_press<'a>(
        &mut self,
        delivery: &Delivery,
        at: Option<Pos2>,
        layer: &impl Fn(LayerId) -> Option<&'a Layer>,
    ) {
        // Its own layer's camera, else that of the nearest editor placing it, as `owner` finds
        // the camera its asks go to.
        let own = self
            .cameras
            .iter()
            .position(|camera| camera.spec.layer == delivery.target);
        let Some(index) = own.or_else(|| {
            let placing: Vec<usize> = self
                .cameras
                .iter()
                .enumerate()
                .filter(|(_, camera)| {
                    camera
                        .spec
                        .placed
                        .iter()
                        .any(|placed| placed.layer == delivery.target)
                })
                .map(|(index, _)| index)
                .collect();
            placing.iter().copied().find(|index| {
                let covers = &self.cameras[*index].spec.covers;
                !placing
                    .iter()
                    .any(|other| covers.contains(&self.cameras[*other].spec.layer))
            })
        }) else {
            return;
        };
        let camera = &mut self.cameras[index];
        let now = at.and_then(|at| camera.local(at, layer(camera.spec.layer)?));
        let (pointer, heard, phase) = match &delivery.input {
            Input::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
            } => (
                Pointer::Mouse,
                *pos,
                match pressed {
                    true => TouchPhase::Start,
                    false => TouchPhase::End,
                },
            ),
            Input::PointerMoved(pos) => (Pointer::Mouse, *pos, TouchPhase::Move),
            Input::Touch { id, phase, pos, .. } => (Pointer::Finger(*id), *pos, *phase),
            _ => return,
        };
        match phase {
            TouchPhase::Start if camera.pressed.is_none() => {
                if let Some(now) = now {
                    camera.pressed = Some(Press {
                        pointer,
                        target: delivery.target,
                        surface: delivery.surface,
                        from: now,
                        at: now,
                        heard,
                    });
                }
            }
            TouchPhase::Move => {
                if let (Some(press), Some(now)) = (
                    camera
                        .pressed
                        .as_mut()
                        .filter(|press| press.pointer == pointer),
                    now,
                ) {
                    press.at = now;
                    press.heard = heard;
                }
            }
            TouchPhase::End | TouchPhase::Cancel => {
                if camera.pressed.is_some_and(|press| press.pointer == pointer) {
                    camera.pressed = None;
                }
            }
            TouchPhase::Start => {}
        }
    }
}

/// What a finger's input did to the cameras (`Cameras::touched`).
enum Touched {
    /// A camera took it, moving if `moved`, or it does nothing (canvas touch is off). `hears` goes
    /// out: the fingers called off where they were heard to land, or that they tapped together.
    Taken { hears: Vec<Delivery>, moved: bool },
    /// It goes on to the layer it was routed to.
    Heard,
}

#[cfg(test)]
mod tests;
