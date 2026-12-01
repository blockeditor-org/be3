//! The camera of each pan-and-zoom editor the root shows with a frame of its own (a canvas in a
//! tab, or a joined dock's tab holding its content), as be-host's own UI keeps one for its
//! views (guides/pan_and_zoom.md, Who owns the camera;
//! decisions/a_roots_camera_is_the_host_camera_for_its_editors.md). It is the root's: the editor
//! asks it to move (`shell-message.change-view`, which its app sends the root as it sends
//! everything it tells the shell), the gestures over its content move it (the wheel, Ctrl and
//! the wheel, a pinch, a middle drag or a drag with Space held, and the editor's own
//! `pan-drag`), and it keeps a fit the editor declares followed until something moves it. Each
//! change tells the root's host the part of its world the editor shows (`host.place-content`,
//! with the camera's scale), which hands it on to the editor (`editor-event.view-changed`).
//!
//! A child placed by a parent (a card on a canvas, or one taking its placer's frame) keeps no
//! camera, as under be-host: its view follows its place (`Children`).

use be_lib_geometry::{Pos2, Rect, Vec2};
use be_lib_layers::LayerId;
use be_lib_ui_types::input::{Input, Key, Modifiers, PointerButton, ScrollDelta, TouchpadGesture};
use be_sdk_api::{EditorInstanceId, FitArea, ViewChange};
use be_wasm_root_api::{PlacedContent, ViewRect, ViewSize, guest::host};

use crate::Delivery;

/// How far a camera zooms out and in, as be-host's camera does.
const MIN_ZOOM: f32 = 1.0 / 64.0;
const MAX_ZOOM: f32 = 32.0;
/// How far a line or a page of a wheel scrolls, in points, as beui counts them.
const SCROLL_LINE: f32 = 40.0;
const SCROLL_PAGE: f32 = 800.0;
/// How much a point of Ctrl and the wheel zooms, as be-host's camera does.
const WHEEL_ZOOM: f32 = 0.002;

/// What a camera is kept for, as a settle says: the editor and the screen holding its content.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CameraSpec {
    /// The handle of the app's instance, and the editor.
    pub instance: u64,
    pub editor: EditorInstanceId,
    /// The block it shows, whose camera is remembered while the root runs, so the block reopens
    /// where the person left it, as be-host remembers it.
    pub block: Option<[u8; 16]>,
    /// The layers of the children its views place, any number of levels deep: the gestures over
    /// them move this camera.
    pub covers: Vec<LayerId>,
    /// The layer showing the screen that holds its content.
    pub layer: LayerId,
    /// Where its content shows in that screen, in the screen's points.
    pub area: Rect,
    /// The pixels per point the screen is painted at: the router hands a layer its input in
    /// those.
    pub raster: f32,
    /// The size its content wants, as it last told the shell.
    pub intrinsic: Option<Vec2>,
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

/// One editor's camera.
#[derive(Debug)]
pub(crate) struct Camera {
    spec: CameraSpec,
    viewport: Viewport,
    /// The fit the editor keeps (`view-change.keep-fitted`).
    fitted: Option<FitArea>,
    /// What the host was told last: the rect its content shows at, and the scale.
    told: Option<(Rect, f32)>,
    /// A pan under way with the pointer, from where it last was, in the layer's pixels.
    dragging: Option<Pos2>,
    /// Where a press on its layer is held, in its pixels: an editor's `pan-drag` pans from it.
    pressed: Option<Pos2>,
    /// Where the pointer last was over its layer, in its pixels: Ctrl and the wheel zoom about it.
    pointer: Option<Pos2>,
    /// A touchpad pinch's spread when last heard, against when it began.
    pinch: f32,
}

impl Camera {
    fn new(spec: CameraSpec) -> Self {
        Self {
            spec,
            viewport: Viewport::default(),
            fitted: None,
            told: None,
            dragging: None,
            pressed: None,
            pointer: None,
            pinch: 1.0,
        }
    }

    /// The size of the world it shows: its area's, or more where the content wants more.
    fn content(&self) -> Vec2 {
        let size = self.spec.area.size().max(Vec2::splat(1.0));
        match self.spec.intrinsic {
            Some(intrinsic) => size.max(intrinsic),
            None => size,
        }
    }

    /// Where its content shows, in the screen's points.
    fn shown(&self) -> Rect {
        Rect::from_center_size(
            self.spec.area.center() + self.viewport.pan,
            self.content() * self.viewport.zoom,
        )
    }

    fn pan(&mut self, by: Vec2) {
        self.viewport.pan += by;
        self.viewport.moved = true;
    }

    /// Zooms by `factor` about `anchor`, in the screen's points: its area's centre for none.
    fn zoom(&mut self, factor: f32, anchor: Option<Pos2>) {
        let anchor = anchor.unwrap_or_else(|| self.spec.area.center());
        let old = self.viewport.zoom;
        let new = (old * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if new != old {
            let offset = anchor - self.spec.area.center();
            self.viewport.pan = offset - (offset - self.viewport.pan) * (new / old);
            self.viewport.zoom = new;
        }
        self.viewport.moved = true;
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

    fn hear(&mut self, change: ViewChange) {
        match change {
            ViewChange::Pan(by) => self.pan(by),
            ViewChange::Zoom { factor, anchor } => {
                self.zoom(factor, anchor.map(|at| Pos2::new(at.x, at.y)));
            }
            ViewChange::KeepFitted(area) => self.fitted = area,
            ViewChange::Fit => {
                self.viewport.moved = false;
            }
            ViewChange::PanDrag => {
                if let Some(at) = self.pressed {
                    self.dragging = Some(at);
                }
            }
        }
        self.follow();
    }

    /// Tells the host the part of its world the editor shows, once it changed.
    fn tell(&mut self) {
        let shown = (self.shown(), self.viewport.zoom);
        if self.told == Some(shown) {
            return;
        }
        self.told = Some(shown);
        let (rect, zoom) = shown;
        let told = host::place_content(PlacedContent {
            instance: self.spec.instance,
            editor: self.spec.editor.0,
            content: ViewRect {
                min_x: rect.min.x,
                min_y: rect.min.y,
                max_x: rect.max.x,
                max_y: rect.max.y,
            },
            intrinsic: self.spec.intrinsic.map(|size| ViewSize {
                width: size.x,
                height: size.y,
            }),
            scale: Some(zoom),
        });
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = told.await;
        });
    }

    /// Whether `at`, in its layer's pixels, is over its content.
    fn over(&self, at: Pos2) -> bool {
        let raster = self.spec.raster.max(f32::EPSILON);
        self.spec.area.contains(Pos2::new(at.x / raster, at.y / raster))
    }

    fn points(&self, at: Pos2) -> Pos2 {
        let raster = self.spec.raster.max(f32::EPSILON);
        Pos2::new(at.x / raster, at.y / raster)
    }
}

/// The cameras of every editor shown with a frame of its own, and what the gestures over them
/// need of the input routed so far.
#[derive(Debug, Default)]
pub(crate) struct Cameras {
    cameras: Vec<Camera>,
    /// Where each block's camera looked when it was let go of last.
    remembered: Vec<([u8; 16], Viewport)>,
    /// Whether Space is held: a drag over a camera's content pans it then.
    space: bool,
    modifiers: Modifiers,
}

impl Cameras {
    /// Keeps a camera for each of `specs`, made as one first shows and let go of once it no
    /// longer does, hears what each editor asked of its camera (`changes`), and tells the host
    /// of each that changed.
    pub(crate) fn keep(
        &mut self,
        specs: Vec<CameraSpec>,
        changes: Vec<(u64, EditorInstanceId, ViewChange)>,
    ) {
        let mut kept = Vec::with_capacity(specs.len());
        for spec in specs {
            let mut camera = match self.cameras.iter().position(|camera| {
                (camera.spec.instance, camera.spec.editor) == (spec.instance, spec.editor)
            }) {
                Some(at) => self.cameras.swap_remove(at),
                None => {
                    let mut camera = Camera::new(spec.clone());
                    if let Some((_, viewport)) = spec
                        .block
                        .and_then(|block| self.remembered.iter().find(|(held, _)| *held == block))
                    {
                        camera.viewport = *viewport;
                    }
                    camera
                }
            };
            camera.spec = spec;
            kept.push(camera);
        }
        for gone in std::mem::replace(&mut self.cameras, kept) {
            self.remember(&gone);
        }
        for camera in &self.cameras {
            let (block, viewport) = (camera.spec.block, camera.viewport);
            if let Some(block) = block {
                self.remembered.retain(|(held, _)| *held != block);
                self.remembered.push((block, viewport));
            }
        }
        for (instance, editor, change) in changes {
            if let Some(camera) = self
                .cameras
                .iter_mut()
                .find(|camera| (camera.spec.instance, camera.spec.editor) == (instance, editor))
            {
                camera.hear(change);
            }
        }
        for camera in &mut self.cameras {
            camera.follow();
            camera.tell();
        }
    }

    fn remember(&mut self, camera: &Camera) {
        if let Some(block) = camera.spec.block {
            self.remembered.retain(|(held, _)| *held != block);
            self.remembered.push((block, camera.viewport));
        }
    }

    /// Takes the gestures over a camera's content out of `routed`, the deliveries one window's
    /// input made, and moves the camera: the editor never hears them, as under be-host, where
    /// they are the host's.
    pub(crate) fn gestures(&mut self, routed: Vec<Delivery>) -> Vec<Delivery> {
        let mut out = Vec::with_capacity(routed.len());
        let mut moved = false;
        for delivery in routed {
            match &delivery.input {
                Input::Modifiers(modifiers) => self.modifiers = *modifiers,
                Input::Key(stroke) if stroke.key == Some(Key::Space) && !stroke.repeat => {
                    self.space = stroke.pressed;
                }
                Input::Focus(false) => self.space = false,
                _ => {}
            }
            // Over a child it places, only the wheel and a pinch are its: the rest is the child's.
            let covered = |camera: &&mut Camera| camera.spec.covers.contains(&delivery.target);
            let wheel = matches!(
                delivery.input,
                Input::Scroll(_) | Input::Zoom(_) | Input::Touchpad(TouchpadGesture::Pinched { .. })
            );
            // The outermost camera takes it: one covering the layer before the layer's own.
            let at = match wheel {
                true => self.cameras.iter_mut().position(|camera| covered(&camera)),
                false => None,
            }
            .or_else(|| {
                self.cameras
                    .iter()
                    .position(|camera| camera.spec.layer == delivery.target)
            });
            let Some(camera) = at.map(|at| &mut self.cameras[at]) else {
                out.push(delivery);
                continue;
            };
            let raster = camera.spec.raster.max(f32::EPSILON);
            let taken = match &delivery.input {
                Input::Scroll(delta) => {
                    let by = match *delta {
                        ScrollDelta::Pixels(by) => by / raster,
                        ScrollDelta::Lines(by) => by * SCROLL_LINE,
                        ScrollDelta::Pages(by) => by * SCROLL_PAGE,
                    };
                    match self.modifiers.ctrl && by.y != 0.0 {
                        true => {
                            let anchor = camera.pointer.map(|at| camera.points(at));
                            camera.zoom((by.y * WHEEL_ZOOM).exp(), anchor);
                        }
                        false => camera.pan(by),
                    }
                    true
                }
                Input::Zoom(factor) => {
                    let anchor = camera.pointer.map(|at| camera.points(at));
                    camera.zoom(*factor, anchor);
                    true
                }
                Input::Touchpad(TouchpadGesture::PinchBegan(_)) => {
                    camera.pinch = 1.0;
                    true
                }
                Input::Touchpad(TouchpadGesture::Pinched { delta, scale, .. }) => {
                    let factor = scale / camera.pinch.max(f32::EPSILON);
                    camera.pinch = *scale;
                    let anchor = camera.pointer.map(|at| camera.points(at));
                    camera.zoom(factor, anchor);
                    camera.pan(*delta / raster);
                    true
                }
                Input::Touchpad(TouchpadGesture::PinchEnded(_)) => true,
                Input::PointerButton {
                    pos,
                    button,
                    pressed: true,
                } if camera.over(*pos)
                    && (*button == PointerButton::Middle
                        || (*button == PointerButton::Primary && self.space)) =>
                {
                    camera.dragging = Some(*pos);
                    true
                }
                Input::PointerButton { pos, pressed, .. } => {
                    camera.pressed = pressed.then_some(*pos);
                    match (camera.dragging, *pressed) {
                        (Some(_), false) => {
                            camera.dragging = None;
                            true
                        }
                        _ => false,
                    }
                }
                Input::PointerMoved(at) => {
                    camera.pointer = Some(*at);
                    match camera.dragging {
                        Some(from) => {
                            camera.pan((*at - from) / raster);
                            camera.dragging = Some(*at);
                            true
                        }
                        None => false,
                    }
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
            for camera in &mut self.cameras {
                camera.tell();
            }
        }
        out
    }
}
