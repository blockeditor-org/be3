use std::cell::Cell;

use crate::bleed::{self, Bleed};
use crate::drag::DragEnd;
use crate::gestures;
use accesskit::{Node, Role};
use be_lib_motion::rubber_band::MINIMUM_VELOCITY;
use be_lib_motion::zoom::Glide;

use beui_view::animation::{Animation, create_animation};
use beui_view::measure::window_scale;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::CanvasView;
use beui_view::types::region::Area;
use beui_view::types::{
    CursorIcon, FingerClaim, Key, KeyAt, KeyEvent, KeyPhase, KeyPress, KeyReveal, PointerButton,
    PointerId, PointerInput, PointerPress, PointerStage, Presses, ScrollGesture, Sides,
    TOUCH_DRAG_THRESHOLD, ZoomGesture,
};
use beui_view::types::{Pos2, Rect, Vec2, pos2};

pub const MIN_SCALE: f32 = 1.0 / 64.0;
pub const MAX_SCALE: f32 = 32.0;

const ZOOM_PER_SCROLL_POINT: f32 = 0.002;
const KEY_STEP: f32 = 40.0;
/// One step of zooming in or out: a `+` or `-` key, a zoom button.
pub const ZOOM_STEP: f32 = 1.25;
/// How near where it goes a camera counts as there, in points: it does not glide so little.
const STILL: f32 = 0.01;

/// Where a camera looks: the point of the world in the middle of what shows it, beneath the bars
/// over that too, and how large. So a bar that comes, goes or is carried moves nothing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PanZoomView {
    pub center: [f64; 2],
    pub scale: f32,
}

impl PanZoomView {
    pub fn new(center: Pos2, scale: f32) -> Self {
        Self {
            center: [center.x, center.y].map(f64::from),
            scale,
        }
    }

    /// The whole of `area` in the middle of a `room` that lies `aside` of the middle, no smaller
    /// than `least` and no larger than `most`.
    fn fitted(area: Rect, room: Vec2, aside: Vec2, (least, most): (f32, f32)) -> Self {
        let fits = |room: f32, length: f32| match length > 0.0 && room > 0.0 {
            true => room / length,
            false => 1.0,
        };
        let scale = fits(room.x, area.width())
            .min(fits(room.y, area.height()))
            .clamp(least, most);
        Self::new(area.center(), scale).panned(aside)
    }

    /// Moved by `by` points of what shows it.
    fn panned(self, by: Vec2) -> Self {
        let by = [by.x, by.y].map(|by| f64::from(by) / f64::from(self.scale));
        Self {
            center: [self.center[0] - by[0], self.center[1] - by[1]],
            ..self
        }
    }

    /// Zoomed by `factor`, what shows at `about`, from the middle, staying there.
    fn zoomed(self, factor: f32, about: Vec2, (least, most): (f32, f32)) -> Self {
        let scale = (self.scale * factor).clamp(least, most);
        let beside = self.panned(-about);
        Self { scale, ..beside }.panned(about)
    }

    /// The camera in the points `middle`, the middle of what shows it, is in, over the world as
    /// seen from `anchor`.
    fn about(self, middle: Pos2, anchor: [f64; 2]) -> CanvasView {
        let from = |middle: f32, axis: usize| {
            let beside = self.center[axis] - anchor[axis];
            (f64::from(middle) - beside * f64::from(self.scale)) as f32
        };
        CanvasView::new(pos2(from(middle.x, 0), from(middle.y, 1)), self.scale)
    }

    /// `camera`, which is about the origin, as seen from `anchor`.
    fn of(camera: CanvasView, anchor: [f64; 2]) -> Self {
        let view = Self::new(camera.to_canvas(Pos2::ZERO), camera.scale);
        Self {
            center: [view.center[0] + anchor[0], view.center[1] + anchor[1]],
            ..view
        }
    }
}

/// What a press on a camera's world took hold of (`Camera::grab`).
#[derive(Clone, Copy)]
struct Grabbed {
    /// Where in the window it landed.
    landed: Pos2,
    /// The point of the world, from its origin: where it is seen from changes on the way.
    world: [f64; 2],
    dragged: bool,
}

/// A camera let go of as it was dragged: how it runs on, and which way.
type Throw = (Fling, Vec2);

/// A camera's way to where it goes, as seen from the middle of that as it set out.
type Way = (Glide, [f64; 2]);

/// The camera over a world that a [`PanZoom`] shows and moves. It fits `fit` in what is clear of
/// the bars over it, whatever room there is, until something moves it, and again from `fit()`;
/// with nothing to fit it looks at the world's origin, in the middle of its page, whatever bars
/// float over that.
///
/// A command (`zoom`, `zoom_to`, `fit`) is glided to and goes on from where the one before goes;
/// `pan`, `reveal` and `keep` move it at once, and `grab`, `drag` and `throw` as what is pressed on
/// it does.
///
/// A world with more to it than an `f32` tells apart (a map) is seen from a point beside where the
/// camera looks (`anchored`): what the camera says and takes is from there, all but its fit.
#[derive(Clone, Copy)]
pub struct Camera {
    /// Where it was moved to: none while it follows its fit.
    kept: Signal<Option<PanZoomView>>,
    /// Where it looks, or goes to while it glides.
    target: Memo<PanZoomView>,
    glide: Signal<Option<Way>>,
    thrown: Signal<Option<Throw>>,
    grabbed: StoredCell<Option<Grabbed>>,
    /// How large its fit may be, and it with that, of 100%.
    fits_to: Signal<f32>,
    /// The scale that is 100%.
    full: Memo<f32>,
    fulls: Signal<Option<Memo<f32>>>,
    /// The least scale it zooms to, and the most.
    limits: Memo<(f32, f32)>,
    anchors: Signal<Option<Memo<[f64; 2]>>>,
    anchor: Memo<[f64; 2]>,
    frames: Animation,
    shown: Memo<PanZoomView>,
    /// Where it looks, in the points of what shows it.
    view: Memo<Option<CanvasView>>,
    scale: Memo<f32>,
    clear: Memo<Rect>,
    drawn: Memo<Rect>,
    /// The node that shows it, and its size.
    node: Signal<Option<NodeId>>,
    size: Signal<Vec2>,
    /// The insets it reaches out over, and what lies over the rest, in that one's points.
    insets: Signal<Sides>,
    covers: Signal<Vec<Rect>>,
    covered: Memo<Sides>,
    panning: Signal<bool>,
    focused: Signal<bool>,
}

impl PartialEq for Camera {
    fn eq(&self, other: &Self) -> bool {
        self.kept == other.kept
    }
}

impl Camera {
    /// A camera of the component that makes it, which keeps `fit`, a part of the world, fitted.
    pub fn new<M>(fit: impl IntoPropValue<Prop<Option<Rect>>, M>) -> Self {
        let fit = fit.into_prop_value().memo();
        let kept = create_signal(None::<PanZoomView>);
        let glide = create_signal(None::<Way>);
        let thrown = create_signal(None::<Throw>);
        let fits_to = create_signal(1.0_f32);
        let fulls = create_signal(None::<Memo<f32>>);
        let full = create_memo(move || fulls.get().map_or(1.0, |full| full.get()));
        let anchors = create_signal(None::<Memo<[f64; 2]>>);
        let size = create_signal(Vec2::ZERO);
        let insets = create_signal(Sides::ZERO);
        let covers = create_signal(Vec::new());
        let covered = create_memo(move || {
            let insets = insets.get();
            let page = clear_of(size.get(), insets).size();
            insets + covers.with(|covers| bleed::covered(covers, page))
        });
        let clear = create_memo(move || clear_of(size.get(), covered.get()));
        let limits = create_memo(move || {
            let most = fits_to.get().max(MAX_SCALE);
            (MIN_SCALE * full.get(), most * full.get())
        });
        let target = create_memo(move || {
            kept.get().unwrap_or_else(|| {
                let Some(area) = fit.get() else {
                    let page = clear_of(size.get(), insets.get());
                    let aside = page.center() - middle(size.get());
                    return PanZoomView::new(Pos2::ZERO, 1.0).panned(aside);
                };
                let clear = clear.get();
                let aside = clear.center() - middle(size.get());
                let most = fits_to.get() * full.get();
                PanZoomView::fitted(area, clear.size(), aside, (limits.get().0, most))
            })
        });
        let shown = create_memo(move || {
            let to = target.get();
            glide.get().map_or(to, |(glide, from)| {
                PanZoomView::of(glide.at(to.about(Pos2::ZERO, from)), from)
            })
        });
        let anchor = create_memo(move || anchors.get().map_or([0.0; 2], |anchor| anchor.get()));
        let camera = move || shown.get().about(middle(size.get()), anchor.get());
        let world = move |shown: Rect| {
            let camera = camera();
            Rect::from_min_max(camera.to_canvas(shown.min), camera.to_canvas(shown.max))
        };
        let frames = create_animation(
            move |frame| {
                if let Some((mut fling, way)) = thrown.get_untracked() {
                    let by = way * fling.advance(frame.delta.as_secs_f32());
                    kept.set(Some(target.get_untracked().panned(by)));
                    let moving = !fling.done();
                    thrown.set(moving.then_some((fling, way)));
                    return moving;
                }
                let Some((mut gliding, from)) = glide.get_untracked() else {
                    return false;
                };
                let moving = gliding.step(frame.delta);
                glide.set(moving.then_some((gliding, from)));
                moving
            },
            move || {
                thrown.set(None);
                glide.set(None);
            },
        );
        Self {
            kept,
            target,
            glide,
            thrown,
            grabbed: StoredCell::new(None),
            fits_to,
            full,
            fulls,
            limits,
            anchors,
            anchor,
            frames,
            shown,
            view: create_memo(move || Some(camera())),
            scale: create_memo(move || shown.get().scale),
            clear: create_memo(move || world(clear.get())),
            drawn: create_memo(move || world(Rect::from_min_size(Pos2::ZERO, size.get()))),
            node: create_signal(None),
            size,
            insets,
            covers,
            covered,
            panning: create_signal(false),
            focused: create_signal(false),
        }
    }

    /// Has `scale` be 100%, which a zoom is said and limited by, rather than a point for each of
    /// the world's.
    pub fn full(self, scale: impl Fn() -> f32 + 'static) -> Self {
        self.fulls.set(Some(create_memo(scale)));
        self
    }

    /// Fits as large as `scale` of 100%, rather than no larger than that, and zooms in that far
    /// where it is past `MAX_SCALE`.
    pub fn fits_to(self, scale: f32) -> Self {
        self.fits_to.set(scale);
        self
    }

    /// Is seen from the point of the world that `at` gives for where it looks. One that seldom
    /// changes as it looks elsewhere has little laid out again.
    pub fn anchored(self, at: impl Fn(PanZoomView) -> [f64; 2] + 'static) -> Self {
        let anchor = create_memo(move || at(self.shown.get()));
        self.anchors.set(Some(anchor));
        self
    }

    pub fn anchor(self) -> Memo<[f64; 2]> {
        self.anchor
    }

    /// The camera for the `Canvas` that a `PanZoom` holds, in that one's points.
    pub fn view(self) -> Memo<Option<CanvasView>> {
        self.view
    }

    pub fn scale(self) -> Memo<f32> {
        self.scale
    }

    /// How large it shows the world, of 100%.
    pub fn zoomed(self) -> Memo<f32> {
        create_memo(move || self.scale.get() / self.full.get())
    }

    /// The part of the world that shows clear of the bars over it.
    pub fn clear(self) -> Memo<Rect> {
        self.clear
    }

    /// The part of the world that is drawn, also beneath the bars over it.
    pub fn drawn(self) -> Memo<Rect> {
        self.drawn
    }

    /// Whether two fingers or a drag move it now.
    pub fn panning(self) -> ReadSignal<bool> {
        self.panning.read_only()
    }

    /// Whether what shows it has the keyboard.
    pub fn focused(self) -> ReadSignal<bool> {
        self.focused.read_only()
    }

    /// Where it was moved to, or goes to: none while it follows its fit. What `keep` takes back.
    pub fn kept(self) -> ReadSignal<Option<PanZoomView>> {
        self.kept.read_only()
    }

    /// Looks at `view` at once, or follows its fit again.
    pub fn keep(self, view: Option<PanZoomView>) {
        self.thrown.set(None);
        self.glide.set(None);
        self.kept.set(view);
    }

    /// Where `point` of the window, as a `PointerPress` says it, is in the world.
    pub fn to_world(self, point: Pos2) -> Pos2 {
        self.camera().to_canvas(self.local(point))
    }

    /// Where `point` of the world shows in the window.
    pub fn to_window(self, point: Pos2) -> Pos2 {
        let (corner, scale) = self.placed();
        corner + self.camera().to_screen(point).to_vec2() * scale
    }

    /// Pans by `by` points, on its way too.
    pub fn pan(self, by: Vec2) {
        if by == Vec2::ZERO {
            return;
        }
        self.thrown.set(None);
        self.kept.set(Some(self.target.get_untracked().panned(by)));
        if self.glide.get_untracked().is_some() {
            self.glide.update(|glide| {
                if let Some((glide, _)) = glide {
                    glide.pan(by);
                }
            });
        }
    }

    /// Notes where in the world `press` is, for `drag` to keep under it. It stops what runs on as
    /// it was let go of (`throw`), and answers whether it did: such a press was at what moved, so
    /// it picks nothing.
    pub fn grab(self, press: PointerPress) -> bool {
        let caught = self.thrown.get_untracked().is_some();
        self.thrown.set(None);
        self.grabbed.set(Some(Grabbed {
            landed: press.pos,
            world: self.found(press.pos),
            dragged: false,
        }));
        caught
    }

    /// Pans so that what `grab` noted is under `press`.
    pub fn drag(self, press: PointerPress) {
        let Some(mut grabbed) = self.grabbed.get() else {
            return;
        };
        if !grabbed.dragged {
            grabbed.dragged = true;
            if press.touch {
                // It goes on from where it began to drag, not from where it landed, so nothing jumps.
                let moved = press.pos - grabbed.landed;
                let still = moved * (TOUCH_DRAG_THRESHOLD / moved.length()).min(1.0);
                grabbed.world = self.found(grabbed.landed + still);
            }
            self.grabbed.set(Some(grabbed));
        }
        let middle = middle(self.size.get_untracked());
        let shown = self.shown.get_untracked().about(middle, grabbed.world);
        self.pan(self.local(press.pos) - shown.origin);
    }

    /// Lets go of it as it was dragged (`drag`): it runs on from a finger and slows to a stop,
    /// unless something moves it before. A mouse or a pen leaves it where it is.
    pub fn throw(self, end: DragEnd) {
        let dragged = self.grabbed.take().is_some_and(|grabbed| grabbed.dragged);
        if !dragged || end.cancelled || !end.press.touch {
            return;
        }
        let velocity = end.velocity / self.placed().1.max(f32::EPSILON);
        let speed = velocity.length();
        let Some(fling) = Fling::new(speed).filter(|_| speed >= MINIMUM_VELOCITY) else {
            return;
        };
        self.stop();
        self.thrown.set(Some((fling, velocity / speed)));
        self.frames.start();
    }

    /// Zooms by `factor` about the middle of what is clear.
    pub fn zoom(self, factor: f32) {
        let limits = self.limits.get_untracked();
        let to = self.target.get_untracked();
        self.glide_to(Some(to.zoomed(factor, self.aside(), limits)));
    }

    /// Zooms to `zoomed` of 100%, about the middle of what is clear.
    pub fn zoom_to(self, zoomed: f32) {
        let scale = zoomed * self.full.get_untracked();
        self.zoom(scale / self.target.get_untracked().scale);
    }

    /// Has the middle of `area`, a part of the world, in the middle of what is clear.
    pub fn reveal(self, area: Rect) {
        let to = self.target.get_untracked();
        let at = CanvasView::new(Pos2::ZERO - area.center().to_vec2(), 1.0);
        let at = PanZoomView::of(at, self.anchor.get_untracked());
        self.thrown.set(None);
        self.kept.set(Some(
            PanZoomView {
                scale: to.scale,
                ..at
            }
            .panned(self.aside()),
        ));
    }

    /// Has all of `area`, a part of the world, in what is clear, `margin` points within its sides,
    /// as large as that is, up to `most`.
    pub fn show(self, area: Rect, margin: f32, most: f32) {
        let clear = clear_of(self.size.get_untracked(), self.covered.get_untracked());
        let (least, limit) = self.limits.get_untracked();
        let room = clear.expand(-margin).size();
        let limits = (least, limit.min(most));
        self.glide_to(Some(PanZoomView::fitted(area, room, self.aside(), limits)));
    }

    /// Follows its fit again.
    pub fn fit(self) {
        self.glide_to(None);
    }

    fn glide_to(self, to: Option<PanZoomView>) {
        self.thrown.set(None);
        let from = self.shown.get_untracked();
        self.kept.set(to);
        let to = self.target.get_untracked();
        let base = to.center;
        let [from, to] = [from, to].map(|view| view.about(Pos2::ZERO, base));
        let far =
            (to.scale / from.scale - 1.0).abs() > 1e-4 || to.origin.distance(from.origin) > STILL;
        self.glide.set(far.then(|| (Glide::new(from), base)));
        if far {
            self.frames.start();
        }
    }

    /// Stops it where it looks.
    fn stop(self) {
        self.thrown.set(None);
        if self.glide.get_untracked().is_some() {
            self.keep(Some(self.shown.get_untracked()));
        }
    }

    /// Zooms by `factor` from where it looks, what shows at `at` of the window staying there.
    fn zoom_at(self, factor: f32, at: Pos2) {
        if factor == 1.0 {
            return;
        }
        let about = self.local(at) - middle(self.size.get_untracked());
        let limits = self.limits.get_untracked();
        let looked = self.shown.get_untracked();
        self.keep(Some(looked.zoomed(factor, about, limits)));
    }

    /// How far the middle of what is clear is from the middle of it all.
    fn aside(self) -> Vec2 {
        let size = self.size.get_untracked();
        clear_of(size, self.covered.get_untracked()).center() - middle(size)
    }

    /// The point of the world, from its origin, that shows at `point` of the window.
    fn found(self, point: Pos2) -> [f64; 2] {
        let about = self.local(point) - middle(self.size.get_untracked());
        self.shown.get_untracked().panned(-about).center
    }

    fn camera(self) -> CanvasView {
        self.view
            .get_untracked()
            .unwrap_or(CanvasView::new(Pos2::ZERO, 1.0))
    }

    /// The corner of what shows it in the window, and how much larger that is there.
    fn placed(self) -> (Pos2, f32) {
        let node = self.node.get_untracked();
        node.and_then(|node| Some((window_rect(node)?.min, window_scale(node))))
            .unwrap_or((Pos2::ZERO, 1.0))
    }

    fn local(self, point: Pos2) -> Pos2 {
        let (corner, scale) = self.placed();
        Pos2::ZERO + (point - corner) / scale.max(f32::EPSILON)
    }

    /// Whether it takes the key: the arrows pan by a step, `+` and `-` zoom, and `0` goes back to
    /// 100%.
    pub fn key(self, press: KeyPress) -> bool {
        if press.modifiers.alt {
            return false;
        }
        let act: Box<dyn FnOnce()> = match press.key {
            Key::ArrowLeft => Box::new(move || self.pan(Vec2::new(KEY_STEP, 0.0))),
            Key::ArrowRight => Box::new(move || self.pan(Vec2::new(-KEY_STEP, 0.0))),
            Key::ArrowUp => Box::new(move || self.pan(Vec2::new(0.0, KEY_STEP))),
            Key::ArrowDown => Box::new(move || self.pan(Vec2::new(0.0, -KEY_STEP))),
            Key::Plus => Box::new(move || self.zoom(ZOOM_STEP)),
            Key::Minus => Box::new(move || self.zoom(ZOOM_STEP.recip())),
            Key::Zero => Box::new(move || self.zoom_to(1.0)),
            _ => return false,
        };
        if press.pressed {
            act();
        }
        true
    }
}

fn middle(size: Vec2) -> Pos2 {
    Pos2::ZERO + size / 2.0
}

/// What is clear of something `size` large that is `covered` on its sides.
fn clear_of(size: Vec2, covered: Sides) -> Rect {
    let min = pos2(covered.left, covered.top);
    let max = pos2(
        (size.x - covered.right).max(min.x),
        (size.y - covered.bottom).max(min.y),
    );
    Rect::from_min_max(min, max)
}

/// Whether Space is held in the window: a drag pans then.
fn space_held() -> ReadSignal<bool> {
    let held = create_signal(false);
    on_key(
        KeyAt::Window,
        KeyPhase::Capture,
        KeyReveal::Nothing,
        move |event: KeyEvent| {
            if let Some(press) = event.press().filter(|press| press.key == Key::Space) {
                held.set(press.pressed);
            }
            false
        },
    );
    // Let go of while another window has the keyboard, Space is heard by that one.
    let keyboard = use_document_keyboard();
    create_effect(move || {
        if !keyboard.get() {
            held.set(false);
        }
    });
    held.read_only()
}

/// Shows a world through `camera` and moves that by the gestures over it: the wheel, a trackpad,
/// two fingers, a drag with the middle button or with Space held. It reaches beneath the bars over
/// it (`Bleed`), and the camera fits and centres in what they leave clear. Two fingers hold the
/// zoom they began at until they spread or close well past it (`gestures::pan_zoom`), one of them
/// still or not, and leave the camera where it was if they only tapped. Where `secondary_drags`, a
/// finger dragged beside a still one is its holder's instead (`gestures::secondary_drag`), until the
/// other moves too.
///
/// A drag of what holds nothing to drag is the caller's, who hands it to `Camera::grab` as it
/// is pressed, to `Camera::drag` as it moves and to `Camera::throw` as it ends.
///
/// Focused, it answers the keys of `Camera::key` and keeps them from any scroll around it. One in
/// something with keys of its own isn't `focusable`: a press on it leaves the keyboard with that,
/// which hands `Camera::key` the keys it has no use for.
#[component]
pub fn PanZoom(
    camera: Camera,
    #[prop(default = true)] focusable: bool,
    #[prop(default = false)] secondary_drags: bool,
    children: Child,
) -> NodeId {
    // Found by the node, as a test looks elsewhere (`Document::api`).
    ComponentRef::new().fill(camera);
    if let Some(covers) = bleed::use_covers() {
        create_effect(move || camera.covers.set(covers.get()));
    }
    view! {
        <Bleed on_insets={camera.insets}>
            <PanZoomStage camera focusable secondary_drags>{children}</PanZoomStage>
        </Bleed>
    }
}

#[component]
fn PanZoomStage(camera: Camera, focusable: bool, secondary_drags: bool, children: Child) -> NodeId {
    component_accessibility(create_memo(|| Node::new(Role::ScrollView)));
    let recognised = gestures::pan_zoom(
        move |by: Vec2| camera.pan(by),
        move |gesture: ZoomGesture| camera.zoom_at(gesture.factor, gesture.pos),
        move || {
            let scale = camera.target.get_untracked().scale;
            let (least, most) = camera.limits.get_untracked();
            (least / scale, most / scale)
        },
    );
    create_effect(move || camera.panning.set(recognised.panning.get()));
    let cursor = create_memo(move || {
        Some(match camera.panning.get() {
            true => CursorIcon::Grabbing,
            false => CursorIcon::Default,
        })
    });

    let space = space_held();
    // A drag that began with Space held goes on without it.
    let by_hand = store(Cell::new(false));
    // Where it was moved to as the first of the fingers down on it landed.
    let landed = store(Cell::new(None::<Option<PanZoomView>>));
    let fingers = store(Cell::new(0_usize));
    let on_pointer = move |mut input: PointerInput| {
        let finger = matches!(input.pointer, PointerId::Touch(_));
        if finger && input.button == Some(PointerButton::Secondary) && !secondary_drags {
            return false;
        }
        match (input.pointer, input.stage) {
            (PointerId::Touch(_), PointerStage::Down) => {
                camera.stop();
                if fingers.value().replace(fingers.value().get() + 1) == 0 {
                    landed.value().set(Some(camera.kept.get_untracked()));
                }
            }
            (PointerId::Touch(_), PointerStage::Up | PointerStage::Cancel) => {
                let down = fingers.value();
                down.set(down.get().saturating_sub(1));
                if down.get() == 0 {
                    // Once what they moved is read, and before who hears the tap acts on it.
                    after_input(move || {
                        let looked = landed.value().take();
                        if let Some(looked) = looked.filter(|_| fingers_tapped()) {
                            camera.keep(looked);
                        }
                    });
                }
            }
            (_, PointerStage::Down) if input.button == Some(PointerButton::Primary) => {
                by_hand.value().set(space.get_untracked());
            }
            _ => {}
        }
        if input.button == Some(PointerButton::Primary) && by_hand.value().get() {
            input.button = Some(PointerButton::Middle);
        }
        recognised.pointer.call(input)
    };

    let built = view! {
        <Interactive
            focusable
            on_focus_change={match focusable {
                true => Callback::from(camera.focused),
                false => Callback::empty(),
            }}
            on_key={match focusable {
                true => Callback::new(move |press: KeyPress| camera.key(press)),
                false => Callback::empty(),
            }}
            cursor={cursor}
            capture_presses={move || Area::when(space.get())}
            presses={move || match space.get() {
                true => Presses::PRIMARY,
                false => Presses::NONE,
            }}
            takes={FingerClaim::none().pinching()}
            on_wheel={gestures::first_of([
                recognised.wheel,
                gestures::scroll_wheel(None, move |gesture: ScrollGesture| {
                    match gesture.modifiers.ctrl && gesture.delta.y != 0.0 {
                        true => {
                            let factor = (gesture.delta.y * ZOOM_PER_SCROLL_POINT).exp();
                            camera.zoom_at(factor, gesture.pos);
                        }
                        false => camera.pan(gesture.delta),
                    }
                }),
            ])}
            on_pointer
            children={Some(children)}
        />
    };
    camera.node.set(Some(built));
    report_size(built, camera.size);
    built
}
