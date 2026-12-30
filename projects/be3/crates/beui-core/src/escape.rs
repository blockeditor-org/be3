//! Layers that escape their window: with a `LayerSpace`, overlays whose placement
//! `escapes()` are laid out in host coordinates (a zoomed space of their overlay) and
//! painted into a paint window of their own, left out of their window's painting,
//! overlay rects and accessibility tree. Their rects as hit testing and accessibility see
//! them stay in window coordinates; `to_host` maps them to where they are drawn. Native
//! be-host, tests and standalone programs never set a layer space.

use std::rc::Rc;

use be_lib_stable_hash::HashMap;

use crate::base::overlay::OverlayNode;
use crate::context::Context;
use crate::display::{Display, Group, Layer as Shown};
use crate::document::Document;
use crate::damage::Taken;
use crate::frame_output::{EscapedOutput, Moved, WindowOutput};
use crate::layer::{Layer, LayerKind};
use crate::node::NodeOf;
use crate::painter::Shape;
use be_lib_window_system::window::WindowState;
use beui_types::Color32;
use beui_types::Corners;
use beui_types::NodeId;
use beui_types::WindowId;
use beui_types::geometry::Region;
use beui_types::layer::Scrim;
use beui_types::{Pos2, Rect, Rotation, Vec2};

use beui_types::{EscapedLayer, HostTransform, LayerPlacement, LayerSpace, Placement};

pub(crate) type Painting = Vec<(Rc<Display>, Vec2)>;

struct Escape {
    overlay: NodeOf<OverlayNode>,
    id: u64,
    paint: WindowId,
    shown: Option<(EscapedLayer, HostTransform)>,
}

impl Escape {
    /// Whether what was shown of it lies where `layer` does, for what it painted to be told from
    /// what it paints.
    fn stands(&self, layer: &EscapedLayer, to_host: HostTransform) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|(was, placed)| was.rect == layer.rect && *placed == to_host)
    }
}

/// An escaped layer as the frame paints it.
pub(crate) struct EscapedView {
    pub(crate) paint: WindowId,
    /// Where what it is painted and laid out in, its window's points, lies in its host's, which
    /// its painting is kept in.
    pub(crate) to_host: HostTransform,
    /// What of its painting its host shows.
    pub(crate) rect: Rect,
    /// Whether that is what was shown of it before.
    pub(crate) stands: bool,
    pub(crate) pixels_per_point: f32,
}

#[derive(Default)]
pub(crate) struct Escapes {
    spaces: HashMap<WindowId, LayerSpace>,
    held: Vec<Escape>,
    lifted: Vec<NodeId>,
    next: u64,
    pub(crate) paintings: Vec<(WindowId, Painting)>,
    asked: Vec<NodeOf<OverlayNode>>,
}

impl Escapes {
    pub(crate) fn asked(&mut self, overlay: NodeOf<OverlayNode>) {
        if !self.asked.contains(&overlay) {
            self.asked.push(overlay);
        }
    }

    pub(crate) fn paint_window(&self, overlay: NodeOf<OverlayNode>) -> Option<WindowId> {
        self.held
            .iter()
            .find(|escape| escape.overlay == overlay)
            .map(|escape| escape.paint)
    }

    /// The effect their host draws under the layers that escape each window.
    pub(crate) fn effects(&self) -> HashMap<WindowId, &'static str> {
        let spaces = self.spaces.iter();
        spaces
            .filter_map(|(window, space)| Some((*window, space.effect?)))
            .collect()
    }

    pub(crate) fn any(&self) -> bool {
        !self.held.is_empty()
    }

    pub(crate) fn overlays(&self) -> impl Iterator<Item = (NodeId, u64)> + '_ {
        self.held
            .iter()
            .map(|escape| (escape.overlay.id(), escape.id))
    }

    pub(crate) fn paints_into(&self, window: WindowId) -> bool {
        self.held.iter().any(|escape| escape.paint == window)
    }
}

impl Document {
    /// The layer space `window` was shown in as the frame began: the view-side snapshot of what
    /// the platform reads on `Context::windows().layer_space`.
    pub fn layer_space(&self, window: WindowId) -> Option<LayerSpace> {
        self.escapes.spaces.get(&window).copied()
    }

    /// The layer space the overlay being laid out in `window` is laid out in, if it escapes.
    pub(crate) fn escape_space(
        &self,
        placement: Placement,
        window: WindowId,
    ) -> Option<LayerSpace> {
        let lifted = || {
            let overlay = self.laying_out();
            overlay.is_some_and(|overlay| self.escapes.lifted.contains(&overlay))
        };
        self.layer_space(window)
            .filter(|space| space.covered || placement.escapes() || lifted())
    }

    /// Notes, before a layout, which overlays escape only as they stack over one that does: the
    /// layers can't be worked out while a node of theirs is out of the arena, being laid out.
    pub(crate) fn lift_over_escapes(&mut self) {
        self.escapes.lifted.clear();
        if self.escapes.spaces.is_empty() {
            return;
        }
        let layers = self.layers();
        let escaping = layers.iter().filter(|layer| layer.escapes);
        let lifted = escaping
            .filter_map(|layer| layer.overlay)
            .filter(|overlay| {
                let overlay = self.arena.get_as::<OverlayNode>(*overlay);
                !overlay.placement().escapes()
            })
            .map(NodeOf::id);
        let lifted = lifted.collect();
        self.escapes.lifted = lifted;
    }

    pub fn opener_of(&self, node: NodeId) -> NodeId {
        let mut opener = node;
        let mut current = Some(node);
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            let Some(id) = current else {
                break;
            };
            if let Some(overlay) = self.arena.kind_of::<OverlayNode>(id) {
                let held = self.arena.get_as::<OverlayNode>(overlay);
                let trigger = held
                    .trigger
                    .as_ref()
                    .and_then(beui_types::node::NodeRef::try_get);
                let menu = held.kind() == LayerKind::BlocksAll && trigger.is_some();
                let from = trigger.or_else(|| held.anchor_node());
                match (menu || !held.is_open(), from) {
                    (true, Some(from)) if self.contains(from) => {
                        opener = from;
                        current = Some(from);
                        continue;
                    }
                    _ => return opener,
                }
            }
            if Some(id) == self.root {
                break;
            }
            current = self.arena.parent(id);
        }
        opener
    }

    pub(crate) fn follow_layer_spaces(&mut self, ctx: &Context) {
        let spaces = ctx.layer_spaces();
        if spaces != self.escapes.spaces {
            self.escapes.spaces = spaces;
            self.layers_changed();
        }
    }

    pub(crate) fn begin_escapes(&mut self) {
        self.escapes.asked.clear();
    }

    pub(crate) fn sync_escapes(&mut self) {
        let layers = self.layers();
        let escaping: Vec<NodeOf<OverlayNode>> = layers
            .iter()
            .filter(|layer| layer.escapes)
            .filter_map(|layer| layer.overlay)
            .collect();
        let open: Vec<NodeOf<OverlayNode>> =
            layers.iter().filter_map(|layer| layer.overlay).collect();
        // The overlays whose layer is another view of the accessibility tree than it was.
        let mut regrouped: Vec<NodeId> = self
            .escapes
            .held
            .iter()
            .map(|escape| escape.overlay)
            .filter(|overlay| !escaping.contains(overlay) && open.contains(overlay))
            .map(|overlay| overlay.id())
            .collect();
        self.escapes
            .held
            .retain(|escape| escaping.contains(&escape.overlay));
        for overlay in escaping {
            if self.escapes.paint_window(overlay).is_some() {
                continue;
            }
            regrouped.push(overlay.id());
            self.escapes.next += 1;
            let id = self.escapes.next;
            self.escapes.held.push(Escape {
                overlay,
                id,
                paint: WindowId::next(),
                shown: None,
            });
        }
        self.accessibility_tree.borrow_mut().regroup(&regrouped);
    }

    fn escape_id(&self, overlay: NodeOf<OverlayNode>) -> Option<u64> {
        self.escapes
            .held
            .iter()
            .find(|escape| escape.overlay == overlay)
            .map(|escape| escape.id)
    }

    fn painting_bounds(&self, paint: WindowId) -> Rect {
        self.escapes
            .paintings
            .iter()
            .find(|(window, _)| *window == paint)
            .map_or(Rect::NOTHING, |(_, painting)| {
                painting
                    .iter()
                    .fold(Rect::NOTHING, |bounds, (display, at)| {
                        let drawn = display.bounds.translate(*at);
                        match drawn.is_positive() {
                            true => bounds.union(drawn),
                            false => bounds,
                        }
                    })
            })
    }

    /// What the host of the escaped `layer` fills beneath it, where `to_host` takes it.
    fn escaped_scrim(&self, layer: &Layer, to_host: HostTransform) -> Option<Scrim> {
        layer.content?;
        let overlay = layer.overlay?;
        let fill = self.overlay_dims(overlay)?;
        let rect = self.node_rect(self.overlay_scrim(overlay));
        Some(Scrim {
            rect: to_host.rect(rect.filter(Rect::is_positive)?),
            color: self.preferences().resolve_color(fill, None),
        })
    }

    /// In layer order, each after its parent.
    pub fn escaped_layers(&self) -> Vec<EscapedLayer> {
        let layers = self.layers();
        let mut escaped = Vec::new();
        for layer in layers.iter() {
            if !layer.escapes {
                continue;
            }
            let (Some(overlay), Some(space)) = (layer.overlay, self.layer_space(layer.window))
            else {
                continue;
            };
            let Some(id) = self.escape_id(overlay) else {
                continue;
            };
            let Some(paint) = self.escapes.paint_window(overlay) else {
                continue;
            };
            let to_host = space.to_host;
            let node = self.arena.get_as::<OverlayNode>(overlay);
            let reach = space.reach(node.placement());
            let parent = std::iter::successors(layer.parent, |at| layers[*at].parent)
                .find(|at| layers[*at].escapes)
                .and_then(|at| layers[at].overlay)
                .and_then(|parent| self.escape_id(parent));
            let anchor = node.anchor_rect.unwrap_or(Rect::NOTHING);
            let placement = match node.placement() {
                Placement::Edge(edge) => LayerPlacement::Edge(edge),
                _ => LayerPlacement::Anchored(match parent {
                    Some(_) => to_host.rect(anchor),
                    None => anchor,
                }),
            };
            let painted: Vec<Rect> = self
                .layer_paints(layer)
                .into_iter()
                .map(|rect| to_host.rect(rect))
                .collect();
            let content = layer.content.and_then(|content| self.node_rect(content));
            let scrim = self.escaped_scrim(layer, to_host);
            let floating = match (layer.kind, node.placement()) {
                (LayerKind::Inert, _) => layer.shuts_out.and_then(|node| self.node_rect(node)),
                // Presses on what it dims are its own.
                (_, Placement::Edge(_)) if scrim.is_some() => Some(to_host.inverse_rect(reach)),
                _ => content,
            };
            let floating = floating
                .map(|rect| to_host.rect(rect))
                .into_iter()
                .collect();
            let drawn = painted
                .iter()
                .fold(self.painting_bounds(paint), |bounds, rect| {
                    bounds.union(*rect)
                });
            let drawn = drawn.intersect(reach);
            let painted: Vec<Rect> = drawn.is_positive().then_some(drawn).into_iter().collect();
            let rect = match node.placement() {
                Placement::Edge(_) => reach,
                _ => drawn,
            };
            escaped.push(EscapedLayer {
                id,
                parent,
                window: layer.window,
                placement,
                rect: match rect.is_positive() {
                    true => rect,
                    false => Rect::from_min_size(
                        [rect.min, to_host.rect(anchor).min, space.bounds.min]
                            .into_iter()
                            .find(|at| at.x.is_finite() && at.y.is_finite())
                            .unwrap_or(Pos2::ZERO),
                        Vec2::ZERO,
                    ),
                },
                painted,
                floating,
                scrim,
                // One that dims (a confirmation) blocks only its own frame, inside which the
                // document shuts presses out itself: a press in a sibling frame leaves it open.
                dismiss_on_outside_press: layer.reports_outside
                    && !layer.modal
                    && matches!(layer.kind, LayerKind::BlocksAll | LayerKind::Pass),
                trigger: self
                    .overlay_trigger_rect(overlay)
                    .map(|rect| to_host.rect(rect)),
                keyboard: layer.traps,
                blocks_owner: layer.kind == LayerKind::BlocksAll,
                slabs: self.escaped_slabs(layer.window, overlay, to_host),
            });
        }
        escaped
    }

    pub(crate) fn escape_holding(&self, node: NodeId) -> Option<u64> {
        let mut current = Some(node);
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            let id = current?;
            if let Some(overlay) = self.arena.kind_of::<OverlayNode>(id)
                && let Some(escape) = self
                    .escapes
                    .held
                    .iter()
                    .find(|escape| escape.overlay == overlay)
            {
                return Some(escape.id);
            }
            if Some(id) == self.root {
                return None;
            }
            current = self.arena.parent(id);
        }
        None
    }

    /// The escaped layer `node` is in and that layer's `to_host`.
    pub fn escaped_layer_of(&self, node: NodeId) -> Option<(u64, HostTransform)> {
        let mut current = Some(node);
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            let id = current?;
            if let Some(overlay) = self.arena.kind_of::<OverlayNode>(id)
                && let Some(escape) = self
                    .escapes
                    .held
                    .iter()
                    .find(|escape| escape.overlay == overlay)
            {
                let window = self
                    .layers()
                    .iter()
                    .find(|layer| layer.overlay == Some(overlay))?
                    .window;
                return Some((escape.id, self.layer_space(window)?.to_host));
            }
            if Some(id) == self.root {
                return None;
            }
            current = self.arena.parent(id);
        }
        None
    }

    /// Each escaped layer's view, for the frame's damage and moves to settle in.
    pub(crate) fn escaped_views(&self, ctx: &Context) -> Vec<EscapedView> {
        let views = self.escaped_layers().into_iter().filter_map(|layer| {
            let held = self.escapes.held.iter().find(|held| held.id == layer.id)?;
            let space = self.layer_space(layer.window)?;
            let pixels_per_point = ctx.window_pixels_per_point(layer.window);
            Some(EscapedView {
                paint: held.paint,
                rect: layer.rect,
                to_host: space.to_host,
                stands: held.stands(&layer, space.to_host),
                pixels_per_point: pixels_per_point / space.to_host.scale.x,
            })
        });
        views.collect()
    }

    pub(crate) fn publish_escapes(
        &mut self,
        ctx: &Context,
        damage: Option<&Taken>,
        moves: &[(WindowId, Moved)],
    ) {
        let layers = self.escaped_layers();
        let mut outputs = Vec::with_capacity(layers.len());
        let mut targets = Vec::with_capacity(layers.len());
        for layer in layers {
            let Some(space) = self.layer_space(layer.window) else {
                continue;
            };
            let Some(escape) = self
                .escapes
                .held
                .iter()
                .find(|escape| escape.id == layer.id)
            else {
                continue;
            };
            let paint = escape.paint;
            // Its scrim is none of what it shows.
            let placed = EscapedLayer {
                scrim: None,
                ..layer.clone()
            };
            let damage = damage.map_or(Region::NOTHING, |damage| damage.of(paint, layer.rect));
            let moved = moves
                .iter()
                .find(|(window, _)| *window == paint)
                .map(|(_, moved)| *moved);
            let changed = !damage.is_empty() || moved.is_some();
            let changed =
                changed || escape.shown.as_ref().map(|(layer, _)| layer) != Some(&placed);
            let stands = !changed || escape.stands(&layer, space.to_host);
            let painting = self
                .escapes
                .paintings
                .iter()
                .find(|(window, _)| *window == paint)
                .map(|(_, painting)| painting.clone())
                .unwrap_or_default();
            let to_host = space.to_host;
            let size = layer.rect.size();
            let pixels_per_point = ctx.window_pixels_per_point(layer.window) / to_host.scale.x;
            let from = layer.rect.min.to_vec2();
            let (damage, moved) = match stands {
                true => {
                    let moved = moved.map(|Moved { from: held, by }| Moved {
                        from: held.translate(-from),
                        by,
                    });
                    let copied = moved.filter(|moved| moved.whole_pixels(pixels_per_point));
                    let mut within = Region::NOTHING;
                    for rect in damage.rects() {
                        within.add(rect.translate(-from));
                    }
                    if let (Some(moved), None) = (moved, copied) {
                        within.add(moved.to());
                    }
                    (within, copied)
                }
                false => (Region::from(Rect::from_min_size(Pos2::ZERO, size)), None),
            };
            let shown: Vec<Shown> = painting
                .iter()
                .map(|(display, at)| {
                    Shown::Group(
                        Group::Transform {
                            offset: -from,
                            scale: 1.0,
                        },
                        Rc::new([Shown::Display(*at, Rc::clone(display))]),
                    )
                })
                .collect();
            let output = WindowOutput {
                id: paint,
                size,
                layers: Rc::new(shown),
                window: WindowState {
                    appearance: be_lib_window_system::window::Appearance {
                        clear_color: be_lib_window_system::window::Rgba::TRANSPARENT,
                        ..be_lib_window_system::window::Appearance::default()
                    },
                    ..WindowState::default()
                },
                changed,
                damage,
                moved,
                pixels_per_point,
            };
            targets.push((layer.id, layer.window, to_host));
            if let Some(escape) = self
                .escapes
                .held
                .iter_mut()
                .find(|escape| escape.id == layer.id)
            {
                escape.shown = Some((placed, to_host));
            }
            outputs.push(EscapedOutput { layer, output });
        }
        ctx.show_escaped(outputs, targets);
    }

    pub(crate) fn dismiss_layers(&mut self, ctx: &Context) {
        for id in ctx.take_layer_dismissals() {
            let Some(overlay) = self
                .escapes
                .held
                .iter()
                .find(|escape| escape.id == id)
                .map(|escape| escape.overlay)
            else {
                continue;
            };
            if self.escapes.asked.contains(&overlay) || !self.is_overlay_open(overlay.id()) {
                continue;
            }
            // Not on its trigger: the trigger is a node of this document, and a press on it is
            // this document's own input, which already asked the layer (`asked`). What the host
            // reports here fell outside every window this document draws.
            crate::current::run_in(self, |document| {
                document.press_outside(&[overlay], &[]);
            });
        }
    }
}

/// Draws a window and its escaped layers as a host would (`Stepped::snapshot_layers`).
pub fn composite_layers(
    main: &WindowOutput,
    escaped: &[EscapedOutput],
    space: LayerSpace,
    region: Color32,
) -> WindowOutput {
    let corner = space.bounds.min.to_vec2();
    let filled = |rect: Rect, color: Color32| {
        Shown::Shape(Shape::Rect {
            rect: rect.translate(-corner),
            corner_radius: Corners::ZERO,
            stroke_width: 0.0,
            color,
            rotation: Rotation::NONE,
            clip: Rect::EVERYTHING,
        })
    };
    let to_host = space.to_host;
    let shown = Rect::from_min_size(Pos2::ZERO, main.size);
    let backdrop = filled(to_host.rect(shown), region);
    let placed = Shown::Group(
        Group::Transform {
            offset: to_host.origin.to_vec2() - corner,
            scale: to_host.scale.x,
        },
        Rc::clone(&main.layers).iter().cloned().collect(),
    );
    let layers = std::iter::once(backdrop)
        .chain(std::iter::once(placed))
        .chain(escaped.iter().flat_map(|escaped| {
            let scrim = escaped.layer.scrim;
            let scrim = scrim.map(|scrim| filled(scrim.rect, scrim.color));
            let layer = Shown::Group(
                Group::Transform {
                    offset: escaped.layer.rect.min.to_vec2() - corner,
                    scale: 1.0,
                },
                escaped.output.layers.iter().cloned().collect(),
            );
            scrim.into_iter().chain([layer])
        }))
        .collect();
    WindowOutput {
        id: main.id,
        size: space.bounds.size(),
        layers: Rc::new(layers),
        window: main.window.clone(),
        changed: true,
        damage: Region::from(Rect::from_min_size(Pos2::ZERO, space.bounds.size())),
        moved: None,
        pixels_per_point: main.pixels_per_point,
    }
}
