use std::cell::Cell;
use std::time::Duration;

use crate::gestures;
use accesskit::{Node, Role};
use be_lib_motion::zoom::{self, Glide};

use beui_view::animation::{Animation, create_animation};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::CanvasView;
use beui_view::types::{
    CursorIcon, Key, KeyPress, PointerId, PointerInput, PointerStage, ScrollGesture, ZoomGesture,
};
use beui_view::types::{Pos2, Rect, Vec2, pos2};

pub const MIN_SCALE: f32 = 0.05;
pub const MAX_SCALE: f32 = 32.0;

const ZOOM_PER_SCROLL_POINT: f32 = 0.004;
const KEY_STEP: f32 = 40.0;
/// One step of zooming in or out: a `+` or `-` key, a zoom button, `editor.zoom-in`.
pub const ZOOM_STEP: f32 = 1.25;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PanZoomView {
    pub center: Pos2,
    pub scale: f32,
}

impl PanZoomView {
    pub const IDENTITY: Self = Self {
        center: Pos2::ZERO,
        scale: 1.0,
    };

    pub const fn new(center: Pos2, scale: f32) -> Self {
        Self { center, scale }
    }

    /// The camera that centres `center` in `rect`, in the points `rect` is in: a rect at
    /// the origin gives the content-local view `PanZoomHandle::view` hands a `Canvas`;
    /// `PanZoom`'s own gestures use its window rect, with anchors in window points.
    pub fn canvas(self, rect: Rect) -> CanvasView {
        let middle = rect.center();
        CanvasView::new(
            pos2(
                middle.x - self.center.x * self.scale,
                middle.y - self.center.y * self.scale,
            ),
            self.scale,
        )
    }

    /// Where `point`, in the same points as `rect`, is in the world.
    pub fn to_world(self, rect: Rect, point: Pos2) -> Pos2 {
        self.canvas(rect).to_canvas(point)
    }

    pub fn panned(self, delta: Vec2) -> Self {
        Self {
            center: self.center - delta * self.scale.recip(),
            scale: self.scale,
        }
    }

    pub fn zoomed(self, factor: f32, anchor: Pos2, rect: Rect, limits: (f32, f32)) -> Self {
        let about = Pos2::ZERO + (anchor - rect.center());
        Self::of(zoom::zoomed(self.about_middle(), factor, about, limits))
    }

    /// The camera in points from the middle of what shows it.
    fn about_middle(self) -> CanvasView {
        self.canvas(Rect::ZERO)
    }

    fn of(camera: CanvasView) -> Self {
        Self {
            center: camera.to_canvas(Pos2::ZERO),
            scale: camera.scale,
        }
    }
}

pub struct PanZoomHandle {
    /// The camera in the content's own points: hand it to a `Canvas`.
    pub view: Memo<Option<CanvasView>>,
    pub scale: Memo<f32>,
    pub panning: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
}

#[derive(Clone, Copy)]
struct Camera {
    view: Binding<PanZoomView>,
    node: NodeRef,
    min_scale: Memo<f32>,
    max_scale: Memo<f32>,
    gliding: Stored<Cell<Option<Gliding>>>,
}

/// A glide to `to`, last shown at `shown`: moved from there by its owner, it goes no further.
#[derive(Clone, Copy)]
struct Gliding {
    glide: Glide,
    to: PanZoomView,
    shown: PanZoomView,
}

impl Camera {
    fn apply(&self, next: PanZoomView) {
        self.stop();
        self.view.set(next);
    }

    fn pan(&self, delta: Vec2) {
        match self.on_its_way() {
            Some(mut gliding) => {
                gliding.glide.pan(delta);
                gliding.to = gliding.to.panned(delta);
                self.show(gliding);
            }
            None => self.apply(self.view.get_untracked().panned(delta)),
        }
    }

    fn on_its_way(&self) -> Option<Gliding> {
        let gliding = self.gliding.value().get()?;
        (gliding.shown == self.view.get_untracked()).then_some(gliding)
    }

    fn show(&self, mut gliding: Gliding) {
        gliding.shown = PanZoomView::of(gliding.glide.at(gliding.to.about_middle()));
        self.gliding.value().set(Some(gliding));
        self.view.set(gliding.shown);
    }

    /// Moves a glide on by `passed`: whether it is still on its way.
    fn step(&self, passed: Duration) -> bool {
        let Some(mut gliding) = self.on_its_way() else {
            return false;
        };
        let moving = gliding.glide.step(passed);
        if moving {
            self.show(gliding);
        }
        moving
    }

    /// Where a glide goes, or where it looks.
    fn target(&self) -> PanZoomView {
        self.on_its_way()
            .map_or_else(|| self.view.get_untracked(), |gliding| gliding.to)
    }

    fn stop(&self) {
        self.gliding.value().set(None);
    }

    fn arrive(&self) {
        self.apply(self.target());
    }

    fn glide(&self, to: PanZoomView) {
        let shown = self.view.get_untracked();
        self.gliding.value().set(Some(Gliding {
            glide: Glide::new(shown.about_middle()),
            to,
            shown,
        }));
    }

    fn limits(&self) -> (f32, f32) {
        untrack(|| (self.min_scale.get(), self.max_scale.get()))
    }

    /// Whether it takes the key: a zoom is glided to, by `frames`.
    fn key(&self, press: KeyPress, frames: Animation) -> bool {
        if press.modifiers.alt {
            return false;
        }
        let pan = match press.key {
            Key::ArrowLeft => Some(Vec2::new(KEY_STEP, 0.0)),
            Key::ArrowRight => Some(Vec2::new(-KEY_STEP, 0.0)),
            Key::ArrowUp => Some(Vec2::new(0.0, KEY_STEP)),
            Key::ArrowDown => Some(Vec2::new(0.0, -KEY_STEP)),
            _ => None,
        };
        let zoom = match press.key {
            Key::Plus => Some(ZOOM_STEP),
            Key::Minus => Some(ZOOM_STEP.recip()),
            _ => None,
        };
        if pan.is_none() && zoom.is_none() && press.key != Key::Zero {
            return false;
        }
        if !press.pressed {
            return true;
        }
        if let Some(delta) = pan {
            self.pan(delta);
            return true;
        }
        let target = self.target();
        let factor = zoom.unwrap_or(target.scale.recip());
        self.glide(target.zoomed(factor, Pos2::ZERO, Rect::ZERO, self.limits()));
        frames.start();
        true
    }

    fn zoom(&self, factor: f32, anchor: Pos2) {
        let rect = self
            .node
            .try_get()
            .and_then(|node| untrack(|| window_rect(node)))
            .unwrap_or(Rect::ZERO);
        let view = self.view.get_untracked();
        self.apply(view.zoomed(factor, anchor, rect, self.limits()));
    }
}

/// Turns wheel, trackpad, middle-button and pinch gestures over its rectangle
/// into writes to `view`, which the caller may own so toolbars and hosts write the
/// same camera. Two fingers hold the zoom they began at until they spread or close
/// well past it (`gestures::pan_zoom`). Momentum, snapping and clamping to content are the caller's; only
/// `min_scale` and `max_scale` are applied here.
///
/// Focused, the arrows pan by a step, `+` and `-` zoom around the middle, and
/// `0` sets the scale back to one, each glided to; a finger that lands or a write to
/// `view` stops it where it is. It keeps those keys from any scroll around
/// it.
#[component]
pub fn PanZoom(
    #[prop(default = ComponentRef::new())] api: ComponentRef<PanZoomApi>,
    #[prop(default = PanZoomView::IDENTITY)] view: Binding<PanZoomView>,
    #[prop(default = MIN_SCALE)] min_scale: Prop<f32>,
    #[prop(default = MAX_SCALE)] max_scale: Prop<f32>,
    accessibility: Option<Prop<Node>>,
    #[prop(children)] face: Render<PanZoomHandle, NodeId>,
) -> NodeId {
    let size = create_signal(Vec2::ZERO);
    let node = NodeRef::new();
    let current = view;

    let camera = Camera {
        view: current,
        node,
        min_scale: create_memo(move || min_scale.get()),
        max_scale: create_memo(move || max_scale.get()),
        gliding: store(Cell::new(None)),
    };
    let frames = create_animation(
        move |frame| camera.step(frame.delta),
        move || camera.arrive(),
    );

    let accessibility = accessibility.unwrap_or_else(|| Prop::Static(Node::new(Role::ScrollView)));
    component_accessibility(create_memo(move || accessibility.get()));

    let focused = create_signal(false);
    let recognised = gestures::pan_zoom(
        move |delta: Vec2| camera.pan(delta),
        move |gesture: ZoomGesture| camera.zoom(gesture.factor, gesture.pos),
        move || {
            let (scale, (min, max)) = (camera.view.get_untracked().scale, camera.limits());
            (min / scale, max / scale)
        },
    );
    let panning = recognised.panning;
    let cursor = create_memo(move || {
        if panning.get() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Default
        }
    });
    let content_node = face.call(PanZoomHandle {
        view: create_memo(move || {
            Some(
                current
                    .get()
                    .canvas(Rect::from_min_size(Pos2::ZERO, size.get())),
            )
        }),
        scale: create_memo(move || current.get().scale),
        panning,
        focused: focused.read_only(),
    });

    api.fill(PanZoomApi(current));

    let built = view! {
        <Interactive
            focusable=true
            on_focus_change={focused}
            on_key={move |press: KeyPress| camera.key(press, frames)}
            cursor={cursor}
            on_wheel={gestures::first_of([
                recognised.wheel,
                gestures::scroll_wheel(None, move |gesture: ScrollGesture| {
                    if gesture.modifiers.ctrl {
                        let factor = (gesture.delta.y * ZOOM_PER_SCROLL_POINT).exp();
                        camera.zoom(factor, gesture.pos);
                    } else {
                        camera.pan(gesture.delta);
                    }
                }),
            ])}
            on_pointer={move |input: PointerInput| {
                if input.stage == PointerStage::Down && matches!(input.pointer, PointerId::Touch(_)) {
                    camera.stop();
                }
                recognised.pointer.call(input)
            }}
            children={Some(content_node)}
        />
    };
    node.fill(built);
    let measured = measure(built);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            size.set(measured.size());
        }
    });
    built
}

#[derive(Clone, Copy)]
pub struct PanZoomApi(Binding<PanZoomView>);

impl PanZoomApi {
    pub fn view(&self) -> Binding<PanZoomView> {
        self.0
    }
}
