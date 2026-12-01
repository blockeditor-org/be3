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
//! A gesture is the camera's only over its content: its area less the floating chrome its
//! editor reports (`frame-report.floating`), as be-host's `gesture_area` is, so a wheel over
//! the editor's sidebar scrolls the sidebar. It reads the pointer where the window has it,
//! whichever layer the router handed the input to, so a gesture over a child it places is
//! anchored where the pointer is over the camera's own content.
//!
//! A child placed by a parent (a card on a canvas, or one taking its placer's frame) keeps no
//! camera, as under be-host: its view follows its place (`Children`).

use std::collections::HashMap;

use be_lib_geometry::{Pos2, Rect, Vec2};
use be_lib_layers::{Layer, LayerId, Surface};
use be_lib_ui_types::input::{
    Input, Key, Modifiers, PointerButton, ScrollDelta, TouchId, TouchPhase, TouchpadGesture,
};
use be_sdk_api::{EditorInstanceId, FitArea, ViewChange};
use be_wasm_root_api::{PanMode, PlacedContent, ViewRect, ViewSize, guest::host};

use crate::Delivery;

/// How far a camera zooms out and in, as be-host's camera does.
const MIN_ZOOM: f32 = 1.0 / 64.0;
const MAX_ZOOM: f32 = 32.0;
/// How far a line or a page of a wheel scrolls, in points, as beui counts them.
const SCROLL_LINE: f32 = 40.0;
const SCROLL_PAGE: f32 = 800.0;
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
    pub block: Option<[u8; 16]>,
    /// The layers of the children its views place, any number of levels deep: the gestures over
    /// them move this camera.
    pub covers: Vec<LayerId>,
    /// The pan-and-zoom editors of the children its views place, any number of levels deep,
    /// which keep no camera of their own: what they ask of one moves this camera, as be-host's
    /// `CameraOwner` moves the nearest camera above a placed child.
    pub placed: Vec<PlacedPanner>,
    /// The children taking its editor's frame that follow its view
    /// (`child-placement.follows-view`), and the view, with its scale, its editor last laid
    /// them out against: as it moves, each is told its place mapped from that view to the new
    /// one at once, as be-host maps it (`view_rect`), so it moves in the frame the camera does
    /// rather than once its placer laid it out again.
    pub followers: Vec<Follower>,
    pub laid: Option<(Rect, f32)>,
    /// The layer showing the screen that holds its content.
    pub layer: LayerId,
    /// Where its content shows in that screen, in the screen's points.
    pub area: Rect,
    /// Where the screen's floating chrome (dock bars) takes input, in its points: no gesture
    /// over it is the camera's.
    pub floating: Vec<Rect>,
    /// Which gestures move it, as the editor's manifest says.
    pub pan: PanMode,
    /// The pixels per point the screen is painted at: the router hands a layer its input in
    /// those.
    pub raster: f32,
    /// The size its content wants, as it last told the shell.
    pub intrinsic: Option<Vec2>,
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

/// A child taking a camera's editor's frame that follows its view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Follower {
    pub instance: u64,
    pub editor: EditorInstanceId,
    /// Its place and clip, in its placer's view's points, as its placer last laid it out.
    pub rect: Rect,
    pub clip: Rect,
    /// The size its content wants.
    pub intrinsic: Option<Vec2>,
}

/// `rect`, laid out against the view `laid` (its rect and scale), where the view `view` shows
/// it, as be-host's `through` maps it.
fn through(rect: Rect, laid: (Rect, f32), view: (Rect, f32)) -> Rect {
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
    viewport: Viewport,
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
}

/// A finger down on a camera's content.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Finger {
    id: TouchId,
    /// Where it is, in the camera's points.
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
            fitted: None,
            told: None,
            dragging: None,
            pressed: None,
            pinch: 1.0,
            fingers: Vec::new(),
            pinching: false,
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

    /// Hears what the editor asked of it, answering what the layer holding a press the editor
    /// hands it hears: the press cancelled, as be-host's camera cancels it when it takes over.
    fn hear(&mut self, change: ViewChange) -> Option<Delivery> {
        let mut cancel = None;
        match change {
            ViewChange::Pan(by) => self.pan(by),
            ViewChange::Zoom { factor, anchor } => {
                self.zoom(factor, anchor.map(|at| Pos2::new(at.x, at.y)));
            }
            ViewChange::KeepFitted(area) => self.fitted = area,
            ViewChange::Fit => {
                self.viewport.moved = false;
            }
            // Only an editor that pans with one finger hands its presses over, as under be-host.
            ViewChange::PanDrag if self.spec.pan == PanMode::OneFinger => {
                cancel = self.take_press(self.spec.layer);
            }
            ViewChange::PanDrag => {}
        }
        self.follow();
        cancel
    }

    /// Hears what `placed`, an editor its editor places, asked of a camera: a pan, a zoom about
    /// a point of its view, or its press handed over. A fit is the placed editor's own, which
    /// it asks as moves. `layer` answers each layer as the window was drawn last.
    fn hear_placed<'a>(
        &mut self,
        placed: PlacedPanner,
        change: ViewChange,
        layer: &impl Fn(LayerId) -> Option<&'a Layer>,
    ) -> Option<Delivery> {
        let mut cancel = None;
        match change {
            ViewChange::Pan(by) => self.pan(by),
            ViewChange::Zoom { factor, anchor } => {
                // Its view's point where its layer shows it, in this camera's points.
                let anchor = anchor.and_then(|at| {
                    let shown = layer(placed.layer)?;
                    let at = Pos2::new(at.x * placed.raster, at.y * placed.raster);
                    self.local(shown.transform.apply(at), layer(self.spec.layer)?)
                });
                self.zoom(factor, anchor);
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
        // A finger it takes over pans it alone: it pinches nothing.
        if let Pointer::Finger(id) = press.pointer {
            self.fingers.retain(|finger| finger.id != id);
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
        })
    }

    /// What to tell the host of the part of its world the editor shows, once it changed, and of
    /// the places of the children following its view.
    fn tell(&mut self) -> Vec<PlacedContent> {
        let shown = (self.shown(), self.viewport.zoom);
        if self.told == Some(shown) {
            return Vec::new();
        }
        self.told = Some(shown);
        let followed = self.spec.laid.into_iter().flat_map(|laid| {
            self.spec.followers.iter().map(move |follower| {
                let rect = through(follower.rect, laid, shown).intersect(through(
                    follower.clip,
                    laid,
                    shown,
                ));
                PlacedContent {
                    instance: follower.instance,
                    editor: follower.editor.0,
                    content: ViewRect {
                        min_x: rect.min.x,
                        min_y: rect.min.y,
                        max_x: rect.max.x,
                        max_y: rect.max.y,
                    },
                    intrinsic: follower.intrinsic.map(|size| ViewSize {
                        width: size.x,
                        height: size.y,
                    }),
                    scale: None,
                }
            })
        });
        let (rect, zoom) = shown;
        let own = PlacedContent {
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
        };
        std::iter::once(own).chain(followed).collect()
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
            && self.spec.area.contains(at)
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
            ViewChange::Pan(by) => match self.moves.last_mut() {
                Some(ViewChange::Pan(last)) => *last += by,
                _ => self.moves.push(change),
            },
            ViewChange::Zoom { factor, anchor } => match self.moves.last_mut() {
                Some(ViewChange::Zoom {
                    factor: last,
                    anchor: at,
                }) if *at == anchor => *last *= factor,
                _ => self.moves.push(change),
            },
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
    remembered: HashMap<[u8; 16], Viewport>,
    /// What editors asked of a camera not kept yet.
    held: HashMap<(u64, EditorInstanceId), Held>,
    /// The placed editors whose last move a camera took, with the view each had laid out with
    /// then: a view handed through the root's host reaches it a frame or more later, so a move
    /// it asks before it laid out with another (a reveal asked again) is dropped rather than
    /// moving its placer's camera twice.
    awaiting: HashMap<(u64, EditorInstanceId), Option<Rect>>,
    /// What to tell the host since last taken (`take_placed`).
    placed: Vec<PlacedContent>,
    /// Whether Space is held: a drag over a camera's content pans it then.
    space: bool,
    /// Where the mouse pointer is in the main window, in its points: the wheel and a pinch read
    /// it.
    pointer: Option<Pos2>,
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
        // A child keeping a camera of its own follows that, not its placer's view.
        let owning: Vec<(u64, EditorInstanceId)> = kept.iter().map(Camera::key).collect();
        for camera in &mut kept {
            camera
                .spec
                .followers
                .retain(|follower| !owning.contains(&(follower.instance, follower.editor)));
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
                cancels.extend(self.route(key, change, &layer));
            }
        }
        // What each placed editor laid out with now; its moves in this batch go through.
        let mut moving: HashMap<(u64, EditorInstanceId), Option<Rect>> = HashMap::new();
        for (instance, editor, change) in changes {
            let key = (instance, editor);
            match self.owner(key) {
                Some((_, Some(placed)))
                    if matches!(change, ViewChange::Pan(_) | ViewChange::Zoom { .. }) =>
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
                    cancels.extend(self.route(key, change, &layer));
                    // Waited on only once it moved the camera: a zoom held at its limit, or a
                    // pan of nothing, changes no view the child would lay out with.
                    if self.view_of(key) != before {
                        moving.insert(key, now);
                    }
                }
                Some(_) => cancels.extend(self.route(key, change, &layer)),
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

    /// Follows each camera's fit and tells the host of each that moved, remembering where it
    /// looks.
    fn settled(&mut self) {
        for camera in &mut self.cameras {
            camera.follow();
            let placed = camera.tell();
            if !placed.is_empty() {
                if let Some(block) = camera.spec.block {
                    self.remembered.insert(block, camera.viewport);
                }
                self.placed.extend(placed);
            }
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
        let camera = &self.cameras[index];
        Some((camera.shown(), camera.viewport.zoom))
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
    ) -> Option<Delivery> {
        let (index, placed) = self.owner(key)?;
        let camera = &mut self.cameras[index];
        match placed {
            None => camera.hear(change),
            Some(placed) => camera.hear_placed(placed, change, layer),
        }
    }

    /// What to tell the host since last taken (`host.place-content`), in order.
    pub(crate) fn take_placed(&mut self) -> Vec<PlacedContent> {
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
            _ => {}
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
                }
                if ended {
                    camera.dragging = None;
                }
                continue;
            }
            // Two fingers on a camera's content pinch it: the layers that heard them land hear
            // them cancelled.
            if let Input::Touch { id, phase, pos, .. } = delivery.input {
                match self.touched(&delivery, id, phase, pos, at, &layer) {
                    Touched::Taken { cancels, moved: by } => {
                        out.extend(cancels);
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
                        true => camera.zoom((by.y * WHEEL_ZOOM).exp(), Some(local)),
                        false => camera.pan(by),
                    }
                    true
                }
                Input::Zoom(factor) => {
                    camera.zoom(*factor, Some(local));
                    true
                }
                Input::Touchpad(TouchpadGesture::PinchBegan(_)) => {
                    camera.pinch = 1.0;
                    true
                }
                Input::Touchpad(TouchpadGesture::Pinched { delta, scale, .. }) => {
                    let factor = scale / camera.pinch.max(f32::EPSILON);
                    camera.pinch = *scale;
                    camera.zoom(factor, Some(local));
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
            if camera.pinching {
                camera.fingers.push(Finger {
                    id,
                    at: local,
                    heard: None,
                });
                return Touched::Taken {
                    cancels: Vec::new(),
                    moved: false,
                };
            }
            if camera.fingers.is_empty() {
                camera.fingers.push(Finger {
                    id,
                    at: local,
                    heard: Some((delivery.target, delivery.surface, pos)),
                });
                return Touched::Heard;
            }
            // The second: the two pinch it from now on, and what heard the first hears it
            // cancelled, as be-host's gesture area takes it.
            camera.fingers.push(Finger {
                id,
                at: local,
                heard: None,
            });
            camera.pinching = true;
            camera.pressed = None;
            let cancels = camera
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
                    })
                })
                .collect();
            return Touched::Taken {
                cancels,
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
                    if let Some(heard) = finger.heard.as_mut() {
                        heard.2 = pos;
                    }
                }
            }
            TouchPhase::End | TouchPhase::Cancel => {
                camera.fingers.retain(|finger| finger.id != id);
            }
        }
        if !camera.pinching {
            return Touched::Heard;
        }
        let mut moved = false;
        if let (Some((from, apart)), Some((to, now_apart)), false) = (
            before,
            spread(&camera.fingers),
            matches!(phase, TouchPhase::End | TouchPhase::Cancel),
        ) {
            if to != from {
                camera.pan(to - from);
                moved = true;
            }
            if apart > 0.0 && now_apart > 0.0 && now_apart != apart {
                camera.zoom(now_apart / apart, Some(to));
                moved = true;
            }
        }
        // A finger left after a pinch stays the camera's until it lifts.
        if camera.fingers.is_empty() {
            camera.pinching = false;
        }
        if moved {
            camera.follow();
        }
        Touched::Taken {
            cancels: Vec::new(),
            moved,
        }
    }

    /// Ends the mouse's pans, and with `all` every pointer's and the fingers' pinches.
    fn let_go(&mut self, all: bool) {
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
    /// A camera took it, moving if `moved`, and the layers that heard its fingers land hear
    /// them cancelled.
    Taken { cancels: Vec<Delivery>, moved: bool },
    /// It goes on to the layer it was routed to.
    Heard,
}

/// Tells the root's host where each editor's content shows (`host.place-content`).
pub(crate) fn place(placed: Vec<PlacedContent>) {
    for placed in placed {
        let told = host::place_content(placed);
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = told.await;
        });
    }
}

#[cfg(test)]
mod tests;
