//! The layer list (projects/be3/plans/host_as_platform_adapter.md, The layer list): for each OS window, its
//! surfaces in z-order, each with a 2D affine transform, a clip, an opacity, whether it is shown
//! and where it takes input. The host composites it (natively in its wgpu pass, on the web as
//! CSS on the canvases it places), routes input over it with the forwarding router
//! (be-lib-input-router, through `HitTest` here) and finds a window's damage from it.
//!
//! It names surfaces only by handle and holds no pixels, so it means the same to the host, the
//! root guest that will produce it and Space, and to any framework.

use be_lib_geometry::{Pos2, Rect, Vec2, pos2, vec2};
use be_lib_input_router::HitTest;
use be_lib_stable_hash::HashMap;
use be_lib_ui_types::PressClaim;
use be_lib_ui_types::WindowId;
use be_lib_ui_types::effect::{EffectPane, EffectSlab};
use be_lib_ui_types::input::{Modifiers, PointerButton};
use be_wasm_schema::Schema;

/// A layer's identity, stable across frames while it shows the same thing, so damage can tell
/// a layer that moved from one that came.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Schema)]
#[schema(unfrozen)]
pub struct LayerId(pub u64);

impl LayerId {
    /// The layer showing only a fill (`Surface::Fill`) for `layer`: in its place before it shows, or
    /// behind the children it places that do not say what is behind them. Hashed from `layer` under
    /// a tag, so it is no other layer's id, nor that of `layer`, which may already have the keyboard.
    pub fn fill_of(layer: LayerId) -> Self {
        Self(std::hash::BuildHasher::hash_one(
            &be_lib_stable_hash::State::default(),
            ("fill", layer.0),
        ))
    }

    /// The layer showing what `layer` dims beneath itself, hashed from it as `fill_of` is.
    pub fn scrim_of(layer: LayerId) -> Self {
        Self(std::hash::BuildHasher::hash_one(
            &be_lib_stable_hash::State::default(),
            ("scrim", layer.0),
        ))
    }

    /// The layer showing the slab numbered `slab` of those `layer`'s surface lies on
    /// (`Layer::effect`), hashed from it as `fill_of` is.
    pub fn effect_of(layer: LayerId, slab: usize) -> Self {
        Self(std::hash::BuildHasher::hash_one(
            &be_lib_stable_hash::State::default(),
            ("effect", layer.0, slab as u64),
        ))
    }
}

/// What a layer shows, by handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub enum Surface {
    /// One of the root guest's own surfaces. It may have several, such as one below its children
    /// and one above.
    Root(u32),
    /// A screen of an instance, `surface` being the app's surface. `instance` is be-host's
    /// runtime's slot, or for an instance a root guest spawned, its `instance` resource's op
    /// (`be3:sandbox`), which both the root and its host know it by.
    Screen { instance: u64, surface: u32 },
    /// An anchored view's part of an instance's anchored surface (popups, menus).
    Anchored { instance: u64, surface: u32 },
    /// A surface the host owns, such as a program window.
    Host(u64),
    /// No surface: the layer shows only its fill (`Layer::fill`), as a child's place does before
    /// its app first draws it.
    Fill,
}

impl Surface {
    /// The instance whose surface this is.
    pub fn instance(self) -> Option<u64> {
        match self {
            Self::Screen { instance, .. } | Self::Anchored { instance, .. } => Some(instance),
            Self::Root(_) | Self::Host(_) | Self::Fill => None,
        }
    }
}

/// A 2D affine transform, from a surface's pixels to its window's points:
/// `x' = xx·x + yx·y + x`, `y' = xy·x + yy·y + y`, CSS's `matrix(xx, xy, yx, yy, x, y)`.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Affine {
    pub xx: f32,
    pub xy: f32,
    pub yx: f32,
    pub yy: f32,
    pub x: f32,
    pub y: f32,
}

impl Affine {
    pub const IDENTITY: Self = Self {
        xx: 1.0,
        xy: 0.0,
        yx: 0.0,
        yy: 1.0,
        x: 0.0,
        y: 0.0,
    };

    /// The transform taking a surface's pixel `(1, 0)` step to `across`, its `(0, 1)` step to
    /// `down`, and its origin to `origin`.
    pub fn from_axes(across: Vec2, down: Vec2, origin: Pos2) -> Self {
        Self {
            xx: across.x,
            xy: across.y,
            yx: down.x,
            yy: down.y,
            x: origin.x,
            y: origin.y,
        }
    }

    pub fn scaling(scale: f32) -> Self {
        Self {
            xx: scale,
            yy: scale,
            ..Self::IDENTITY
        }
    }

    pub fn apply(&self, point: Pos2) -> Pos2 {
        pos2(
            self.xx * point.x + self.yx * point.y + self.x,
            self.xy * point.x + self.yy * point.y + self.y,
        )
    }

    pub fn across(&self) -> Vec2 {
        vec2(self.xx, self.xy)
    }

    pub fn down(&self) -> Vec2 {
        vec2(self.yx, self.yy)
    }

    pub fn origin(&self) -> Pos2 {
        pos2(self.x, self.y)
    }

    /// This transform followed by `then`.
    pub fn then(&self, then: &Self) -> Self {
        let origin = then.apply(self.origin());
        let across = then.apply(pos2(self.xx, self.xy)) - then.origin();
        let down = then.apply(pos2(self.yx, self.yy)) - then.origin();
        Self::from_axes(across, down, origin)
    }

    pub fn inverse(&self) -> Option<Self> {
        let determinant = self.xx * self.yy - self.yx * self.xy;
        if !determinant.is_finite() || determinant.abs() <= f32::EPSILON * f32::EPSILON {
            return None;
        }
        let (xx, xy, yx, yy) = (
            self.yy / determinant,
            -self.xy / determinant,
            -self.yx / determinant,
            self.xx / determinant,
        );
        Some(Self {
            xx,
            xy,
            yx,
            yy,
            x: -(xx * self.x + yx * self.y),
            y: -(xy * self.x + yy * self.y),
        })
    }

    /// The four corners of `rect` once transformed, from its top left clockwise.
    pub fn corners(&self, rect: Rect) -> [Pos2; 4] {
        [
            rect.min,
            pos2(rect.max.x, rect.min.y),
            rect.max,
            pos2(rect.min.x, rect.max.y),
        ]
        .map(|corner| self.apply(corner))
    }

    /// The upright bounds of `rect` once transformed.
    pub fn bounds(&self, rect: Rect) -> Rect {
        let corners = self.corners(rect);
        corners.iter().skip(1).fold(
            Rect::from_min_max(corners[0], corners[0]),
            |bounds, corner| bounds.union(Rect::from_min_max(*corner, *corner)),
        )
    }
}

/// Where a layer takes input, in its surface's pixels.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Area {
    /// All of what the layer shows.
    #[default]
    Whole,
    /// These rects of it.
    Region(Vec<Rect>),
    /// None of it.
    Nowhere,
}

impl Area {
    fn contains(&self, point: Pos2) -> bool {
        match self {
            Self::Whole => true,
            Self::Region(rects) => rects.iter().any(|rect| rect.contains(point)),
            Self::Nowhere => false,
        }
    }
}

/// Where a layer that `LayerInput::hit` says is hit is not: the place of a child that takes the
/// presses there, shown through it, in its pixels. A convex quad (a child's place, turned as
/// it is drawn) within `clip`, but where `occluders`, the layer's own over the child, are.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Hole {
    /// Its corners in order around it, either way.
    pub corners: [Pos2; 4],
    pub clip: Rect,
    pub occluders: Vec<Rect>,
}

impl Hole {
    /// An upright hole, as big as `rect`.
    pub fn upright(rect: Rect) -> Self {
        Self {
            corners: Affine::IDENTITY.corners(rect),
            clip: rect,
            occluders: Vec::new(),
        }
    }

    pub fn contains(&self, point: Pos2) -> bool {
        if !self.clip.contains(point) || self.occluders.iter().any(|rect| rect.contains(point)) {
            return false;
        }
        // Inside a convex quad, the point is on the same side of each of its edges.
        let sides = (0..4).map(|index| {
            let (from, to) = (self.corners[index], self.corners[(index + 1) % 4]);
            (to - from).x * (point - from).y - (to - from).y * (point - from).x
        });
        let (mut left, mut right) = (false, false);
        for side in sides {
            left |= side < 0.0;
            right |= side > 0.0;
        }
        !(left && right)
    }
}

/// How a layer takes input (projects/be3/plans/host_as_platform_adapter.md, Input).
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct LayerInput {
    /// Where a pointer lands on it.
    pub hit: Area,
    /// Where it is not hit though `hit` says so.
    pub holes: Vec<Hole>,
    /// Where its placer's camera takes wheel, pinch and pan-drag first.
    pub gestures: Area,
    /// Whether it captures presses, as a scrim or a popup does: a press anywhere outside it goes
    /// to its placer, to dismiss it, and to nothing under it. Nothing under it has the keyboard
    /// either, while it shows (`WindowLayers::keyable`).
    pub captures: bool,
    /// Whether it is there only to be looked at: a page on its way out, or one yet to be uncovered.
    /// It takes no press, has no keyboard and is in no accessibility tree (`WindowLayers::keyable`).
    pub inert: bool,
    /// Whether a press gives it the keyboard (popups and the on-screen keyboard never take it).
    pub focuses: bool,
    /// The layer whose surface placed it, so a gesture reaches the right camera.
    pub placer: Option<LayerId>,
}

impl Default for LayerInput {
    fn default() -> Self {
        Self {
            hit: Area::Whole,
            holes: Vec::new(),
            gestures: Area::Nowhere,
            captures: false,
            inert: false,
            focuses: true,
            placer: None,
        }
    }
}

/// One surface placed in a window.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Layer {
    pub id: LayerId,
    pub surface: Surface,
    /// The size of what the surface holds, in its pixels.
    pub size: (u32, u32),
    /// From the surface's pixels to the window's points.
    pub transform: Affine,
    /// The part of the surface shown, in its pixels.
    pub clip: Rect,
    /// The rounding of each of the surface's own corners, from its top left clockwise, in the
    /// window's points: one is rounded where the clip reaches it (`radii`).
    pub corner_radii: [f32; 4],
    pub opacity: f32,
    /// A color filling the clip under the surface, as sRGB red, green, blue and alpha, not
    /// premultiplied: the backdrop a child's app clears its view to, so the room its view grew
    /// into before its app draws there again shows that color and not what lies under the child.
    /// The clip may reach past the surface's size there; the surface shows only within its size.
    /// Under a layer of no surface (`Surface::Fill`), it is all the layer shows.
    pub fill: Option<[u8; 4]>,
    /// The slab of an effect such as glass the layer is, in the surface's pixels: a layer with no
    /// surface, which its host draws over what lies under it, or if it draws no such effect, as
    /// what fills each of the slab's panes.
    pub effect: Option<EffectSlab>,
    /// Whether it shows. A layer not shown still names its surface, whose host keeps what it
    /// shows (a root's last frame of a view it hid, which it shows again at once), and takes no
    /// input.
    pub shown: bool,
    /// Whether a drag under way on it keeps its finger once a second lands
    /// (`WindowRequests::keeps_finger`): what shows says so, whatever input its placer gives it.
    pub keeps_finger: bool,
    pub input: LayerInput,
}

impl Layer {
    /// `color` over `rect` of the window: no surface, and no input.
    pub fn filled(id: LayerId, rect: Rect, color: [u8; 4]) -> Self {
        let size = rect.size();
        Self {
            id,
            surface: Surface::Fill,
            size: (size.x.ceil() as u32, size.y.ceil() as u32),
            transform: Affine {
                x: rect.min.x,
                y: rect.min.y,
                ..Affine::IDENTITY
            },
            clip: Rect::from_min_size(Pos2::ZERO, size),
            corner_radii: [0.0; 4],
            opacity: 1.0,
            fill: Some(color),
            effect: None,
            shown: true,
            keeps_finger: false,
            input: LayerInput {
                hit: Area::Nowhere,
                focuses: false,
                ..LayerInput::default()
            },
        }
    }

    /// The slab `effect`, numbered `slab` of those `layer`'s surface lies on, which lies in the
    /// window as that surface does and is in its pixels. It takes no input. A pane in a round corner
    /// of `layer` is rounded as that is.
    pub fn effect(layer: &Layer, slab: usize, mut effect: EffectSlab) -> Self {
        let scale = layer.transform.across().length().max(f32::EPSILON);
        let (around, radii) = (Affine::IDENTITY.corners(layer.clip), layer.radii());
        for pane in &mut effect.panes {
            let own = Affine::IDENTITY.corners(pane.rect);
            for corner in 0..4 {
                if own[corner].distance(around[corner]) < 0.5 {
                    pane.radii[corner] = pane.radii[corner].max(radii[corner] / scale);
                }
            }
        }
        let whole = effect
            .panes
            .iter()
            .fold(Rect::NOTHING, |whole, pane| whole.union(pane.rect));
        Self {
            id: LayerId::effect_of(layer.id, slab),
            surface: Surface::Fill,
            clip: whole.intersect(layer.clip),
            corner_radii: [0.0; 4],
            fill: None,
            effect: Some(effect),
            input: LayerInput {
                hit: Area::Nowhere,
                focuses: false,
                placer: Some(layer.id),
                ..LayerInput::default()
            },
            ..layer.clone()
        }
    }

    /// The panes of the effect `name` it is a slab of, in the window's points: none of any other.
    pub fn panes(&self, name: &str) -> impl Iterator<Item = EffectPane> + use<'_> {
        let scale = self.transform.across().length();
        let slab = self.effect.as_ref().filter(|slab| slab.effect == name);
        let panes = slab.into_iter().flat_map(|slab| &slab.panes);
        panes.map(move |pane| EffectPane {
            rect: self.to_window(pane.rect),
            ..pane.clone().scaled(scale)
        })
    }

    /// The window's points this layer may draw over.
    pub fn bounds(&self) -> Rect {
        self.transform.bounds(self.clip)
    }

    /// This layer as `surface` shows it, `size` pixels, whose pixels `to` takes to those of the
    /// surface it names: at the same place in the window, but nothing of it past that surface.
    /// Only to be drawn: it takes no input, which the layer itself does.
    pub fn shown_by(&self, surface: Surface, size: (u32, u32), to: &Affine) -> Self {
        let Some(back) = to.inverse() else {
            return self.clone();
        };
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(size.0 as f32, size.1 as f32));
        Self {
            surface,
            size,
            transform: to.then(&self.transform),
            clip: back.bounds(self.clip).intersect(whole),
            input: LayerInput {
                hit: Area::Nowhere,
                ..LayerInput::default()
            },
            ..self.clone()
        }
    }

    /// A point of the window in the surface's pixels.
    pub fn local(&self, at: Pos2) -> Option<Pos2> {
        Some(self.transform.inverse()?.apply(at))
    }

    /// A rect of the surface (an input method's field, damage) in the window's points.
    pub fn to_window(&self, rect: Rect) -> Rect {
        self.transform.bounds(rect)
    }

    /// Whether a pointer at `at` lands on this layer.
    pub fn takes(&self, at: Pos2) -> bool {
        self.shown
            && self.local(at).is_some_and(|local| {
                self.clip.contains(local)
                    && self.input.hit.contains(local)
                    && !self.input.holes.iter().any(|hole| hole.contains(local))
            })
    }

    /// Whether a pointer lands on it anywhere: not on one a child it places fills, all of which is
    /// that child's.
    pub fn reached(&self) -> bool {
        let inside = self.clip.shrink(0.5);
        let corners = Affine::IDENTITY.corners(inside);
        let fills = |hole: &Hole| {
            hole.occluders.is_empty() && corners.iter().all(|corner| hole.contains(*corner))
        };
        self.input.hit != Area::Nowhere && !self.input.holes.iter().any(fills)
    }

    /// The rounding of each corner of the clip: that of the surface's own corner where the clip
    /// reaches it, and none elsewhere.
    pub fn radii(&self) -> [f32; 4] {
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        // Within half a pixel: a clip worked out through transforms ends a hair short of an edge.
        let left = self.clip.min.x <= 0.5;
        let top = self.clip.min.y <= 0.5;
        let right = self.clip.max.x >= width - 0.5;
        let bottom = self.clip.max.y >= height - 0.5;
        let reached = [left && top, right && top, right && bottom, left && bottom];
        std::array::from_fn(|corner| match reached[corner] {
            true => self.corner_radii[corner].max(0.0),
            false => 0.0,
        })
    }

    /// Rounds the corners that lie on those of `placer`, which shows it, as that one's are.
    pub fn round_within(&mut self, placer: &Layer) {
        let corners = |layer: &Layer| layer.transform.corners(layer.clip);
        let (own, around, radii) = (corners(self), corners(placer), placer.radii());
        for corner in 0..4 {
            if own[corner].distance(around[corner]) < 0.5 {
                let radius = &mut self.corner_radii[corner];
                *radius = radius.max(radii[corner]);
            }
        }
    }
}

/// One window's layers, bottom first.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WindowLayers {
    pub window: Option<WindowId>,
    pub layers: Vec<Layer>,
}

impl WindowLayers {
    /// The layer a pointer at `at`, in the window's points, lands on: the topmost layer shown for more
    /// than its looks (`LayerInput::inert`) that takes `at`, or the placer of a layer over it that
    /// captures presses (`HitTest::hit`).
    pub fn topmost(&self, at: Pos2) -> Option<LayerId> {
        let taking = |layer: &&Layer| layer.shown && !layer.input.inert;
        for layer in self.layers.iter().rev().filter(taking) {
            if layer.takes(at) {
                return Some(layer.id);
            }
            if layer.input.captures {
                return layer.input.placer;
            }
        }
        None
    }

    /// The topmost shown layer that captures presses (a dialog, the lock screen), which holds the
    /// keyboard too: only it, what it placed and what is over it may have it (`keyable`).
    pub fn capturing(&self) -> Option<&Layer> {
        let mut layers = self.layers.iter().rev();
        layers.find(|layer| layer.shown && layer.input.captures && !layer.input.inert)
    }

    /// Whether the layer `id` may have the keyboard: it is drawn, not only to be looked at
    /// (`LayerInput::inert`), and not beneath the layer that captures presses (`capturing`).
    pub fn keyable(&self, id: LayerId) -> bool {
        if self.layer(id).is_none_or(|layer| layer.input.inert) {
            return false;
        }
        let Some(capturing) = self.capturing().map(|layer| layer.id) else {
            return true;
        };
        let mut above = self.layers.iter().rev();
        above
            .by_ref()
            .take_while(|layer| layer.id != capturing)
            .any(|layer| layer.id == id)
            || self.placers(id).any(|placer| placer.id == capturing)
    }

    /// `id`'s layer, then each layer that placed it, innermost first. A placer met twice ends
    /// the walk.
    pub fn placers(&self, id: LayerId) -> impl Iterator<Item = &Layer> {
        let mut next = self.layer(id);
        let mut walked = 0;
        std::iter::from_fn(move || {
            let layer = next?;
            // Met before: the chain from `id` holds it within the steps walked.
            let mut seen = self.layer(id);
            for _ in 0..walked {
                if seen.is_some_and(|seen| seen.id == layer.id) {
                    next = None;
                    return None;
                }
                seen = seen.and_then(|seen| self.layer(seen.input.placer?));
            }
            walked += 1;
            next = layer.input.placer.and_then(|placer| self.layer(placer));
            Some(layer)
        })
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }
}

/// Where the surface a layer shows takes a press its own way, in its pixels. Only a press goes by
/// them, which the root routes, so they are no part of the layers: what moves them alone, such as a
/// sheet, changes no layer, and the list the root hands its host holds none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PressAreas {
    /// Where it takes a press ahead of every layer it places (the desktop's Super+drag over a
    /// window's content, a dock's back button over a page): the app's `frame-report.claims`.
    pub claims: Vec<PressClaim>,
    /// Where a press leaves the keyboard where it is: an app's screen (its tool bars) with another
    /// of the app's, so that the text one of them edits keeps it, and a surface of the root's own
    /// (a dock's tab bars) with whatever has it.
    pub keeps_focus: Vec<Rect>,
}

/// A window's layers as its input is routed over them.
#[derive(Clone, Debug, Default)]
pub struct PressedLayers {
    pub window: WindowLayers,
    /// Of the layers whose surface has any.
    pub areas: HashMap<LayerId, PressAreas>,
}

impl std::ops::Deref for PressedLayers {
    type Target = WindowLayers;

    fn deref(&self) -> &WindowLayers {
        &self.window
    }
}

/// The 2D hit test the forwarding router routes a window's input with: against the last
/// committed layers, so a surface that moved this frame is hit where it was, as in a browser.
impl HitTest for PressedLayers {
    type Target = LayerId;

    fn hit(&self, at: Pos2) -> Option<LayerId> {
        self.topmost(at)
    }

    fn local(&self, target: LayerId, at: Pos2) -> Option<Pos2> {
        self.layer(target)?.local(at)
    }

    fn placer(&self, target: LayerId) -> Option<LayerId> {
        self.layer(target)?.input.placer
    }

    fn grants_gestures(&self, target: LayerId, at: Pos2) -> bool {
        self.layer(target).is_some_and(|layer| {
            layer
                .local(at)
                .is_some_and(|local| layer.input.gestures.contains(local))
        })
    }

    fn claims(&self, target: LayerId, at: Pos2, held: Modifiers, button: PointerButton) -> bool {
        let areas = self.areas.get(&target);
        let mut claims = areas.into_iter().flat_map(|areas| &areas.claims);
        let local = self.layer(target).and_then(|layer| layer.local(at));
        local.is_some_and(|local| claims.any(|claim| claim.takes(held, button, local)))
    }

    fn keeps_finger(&self, target: LayerId) -> bool {
        self.layer(target).is_some_and(|layer| layer.keeps_finger)
    }

    fn takes_focus(&self, target: LayerId, at: Pos2, focused: Option<LayerId>) -> bool {
        self.layer(target).is_some_and(|layer| {
            let keeps = || {
                let areas = self.areas.get(&target);
                let mut keeps = areas.into_iter().flat_map(|areas| &areas.keeps_focus);
                (layer.local(at)).is_some_and(|local| keeps.any(|rect| rect.contains(local)))
            };
            let leaves = || match layer.surface {
                Surface::Screen { instance, .. } => focused
                    .and_then(|focused| self.layer(focused))
                    .is_some_and(|focused| {
                        matches!(focused.surface, Surface::Screen { instance: of, .. } if of == instance)
                    }),
                _ => true,
            };
            layer.input.focuses && !(keeps() && leaves())
        })
    }

    /// The layer's surface's pixels a window point covers: a zoomed screen's or program
    /// window's are fewer.
    fn scale(&self, target: LayerId) -> f32 {
        self.layer(target).map_or(1.0, |layer| {
            1.0 / layer.transform.across().length().max(f32::EPSILON)
        })
    }
}

/// The layers of every window the root shows, the root's answer each frame.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct LayerList {
    pub windows: Vec<WindowLayers>,
}

impl LayerList {
    /// The list as the root guest's frame carries it (be-wasm-root-api's `frame-done`).
    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a layer list always encodes")
    }

    /// A list `encode` made, or why the bytes are not one.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        be_wasm_schema::decode(bytes).map_err(|error| format!("not a layer list: {error}"))
    }
}

#[cfg(test)]
mod tests;
