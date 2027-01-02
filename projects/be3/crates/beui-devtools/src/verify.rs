use be_lib_stable_hash::HashMap;
use std::rc::Rc;

use beui_core::damage::bounds;
use beui_core::display::{Display, Group, Part};
use beui_core::fade::Fade;
use beui_core::frame_output::Moved;
use beui_core::paint;
use beui_core::painter::{Shape, placed_shape};
use beui_core::round::Round;
use beui_types::NodeId;
use beui_types::geometry::Region;
use beui_types::{Pos2, Rect, Vec2};

/// A node, whether it is drawn as it was before (`Part::Picture`), and which time of those it is.
type Key = (NodeId, bool, u32);

pub struct Seen {
    nodes: HashMap<Key, Node>,
    roots: Vec<Key>,
    cover: Option<usize>,
}

struct Node {
    shapes: Vec<(usize, Shape)>,
    fades: Vec<Masked>,
    children: Vec<Key>,
    subtree: (usize, Rect),
}

impl Seen {
    pub fn of(painting: &[(Rc<Display>, Vec2)], area: Option<Rect>) -> Self {
        let mut walk = Walk {
            seen: Self {
                nodes: HashMap::default(),
                roots: Vec::new(),
                cover: None,
            },
            area,
            occurrences: HashMap::default(),
            pictured: false,
            count: 0,
        };
        for (display, at) in painting {
            let key = walk.node(display, Place::at(*at), Rect::EVERYTHING, &[]);
            walk.seen.roots.push(key);
        }
        walk.seen
    }

    pub fn shapes(&self) -> impl Iterator<Item = &Shape> {
        self.nodes
            .values()
            .flat_map(|node| node.shapes.iter().map(|(_, shape)| shape))
    }
}

struct Walk {
    seen: Seen,
    area: Option<Rect>,
    occurrences: HashMap<(NodeId, bool), u32>,
    pictured: bool,
    count: usize,
}

#[derive(Clone, Copy)]
struct Place {
    at: Vec2,
    scale: f32,
}

impl Place {
    fn at(at: Vec2) -> Self {
        Self { at, scale: 1.0 }
    }

    fn rect(self, rect: Rect) -> Rect {
        rect.scaled(self.scale).translate(self.at)
    }

    fn within(self, offset: Vec2, scale: f32) -> Self {
        Self {
            at: self.at + offset * self.scale,
            scale: self.scale * scale,
        }
    }

    fn shape(self, shape: &Shape, clip: Rect) -> Shape {
        match self.scale == 1.0 {
            true => placed_shape(shape, self.at, clip),
            false => {
                let mut scaled = shape.clone();
                beui_core::context::scale_shape(&mut scaled, self.scale);
                placed_shape(&scaled, self.at, clip)
            }
        }
    }
}

impl Walk {
    fn node(&mut self, display: &Display, at: Place, clip: Rect, fades: &[Masked]) -> Key {
        let occurrence = self
            .occurrences
            .entry((display.node, self.pictured))
            .or_insert(0);
        let key = (display.node, self.pictured, *occurrence);
        *occurrence += 1;
        let mut node = Node {
            shapes: Vec::new(),
            fades: fades.to_vec(),
            children: Vec::new(),
            subtree: (self.count, at.rect(display.bounds).intersect(clip)),
        };
        self.parts(display, &display.parts, at, clip, fades, &mut node);
        self.seen.nodes.insert(key, node);
        key
    }

    fn parts(
        &mut self,
        display: &Display,
        parts: &[Part],
        at: Place,
        clip: Rect,
        fades: &[Masked],
        node: &mut Node,
    ) {
        for part in parts {
            match part {
                Part::Shapes { start, end, .. } => {
                    for shape in &display.shapes[*start as usize..*end as usize] {
                        let placed = at.shape(shape, clip);
                        let index = self.count;
                        self.count += 1;
                        if let Some(area) = self.area
                            && fades.iter().all(Masked::is_none)
                            && opaque_cover(&placed, area)
                        {
                            self.seen.cover = Some(index);
                        }
                        node.shapes.push((index, placed));
                    }
                }
                Part::Child(_, translation, child) => {
                    let key = self.node(child, at.within(*translation, 1.0), clip, fades);
                    node.children.push(key);
                }
                Part::Picture(translation, picture) => {
                    let around = std::mem::replace(&mut self.pictured, true);
                    let key = self.node(picture, at.within(*translation, 1.0), clip, fades);
                    self.pictured = around;
                    node.children.push(key);
                }
                Part::Group(group, inner) => match *group {
                    Group::Clip(rect) => {
                        let clip = clip.intersect(at.rect(rect));
                        self.parts(display, inner, at, clip, fades, node);
                    }
                    Group::Round(round) => {
                        let round = round.scaled(at.scale, at.at);
                        let clip = clip.intersect(round.bounds());
                        let mut within = fades.to_vec();
                        within.push(Masked {
                            round: Some(round),
                            ..Masked::NONE
                        });
                        self.parts(display, inner, at, clip, &within, node);
                    }
                    Group::Scroll {
                        viewport,
                        offset,
                        scale,
                        ..
                    } => {
                        let clip = clip.intersect(at.rect(viewport));
                        self.parts(display, inner, at.within(offset, scale), clip, fades, node);
                    }
                    Group::Transform { offset, scale } => {
                        self.parts(display, inner, at.within(offset, scale), clip, fades, node);
                    }
                    Group::Mask { fade, opacity, .. } => {
                        let mut within = fades.to_vec();
                        within.push(Masked {
                            fade: fade.scaled(at.scale, at.at),
                            opacity,
                            round: None,
                        });
                        self.parts(display, inner, at, clip, &within, node);
                    }
                    Group::Filter(_) => self.parts(display, inner, at, clip, fades, node),
                },
            }
        }
    }
}

fn opaque_cover(shape: &Shape, area: Rect) -> bool {
    let hides = match shape {
        Shape::Rect { color, .. } => color.alpha() == u8::MAX,
        _ => true,
    };
    hides && paint::covers(shape, area)
}

pub struct Changes {
    pub needed: Vec<(Rect, Why)>,
}

#[derive(Clone, Copy, Debug)]
pub enum Why {
    Added(NodeId),
    Removed(NodeId),
    Faded(NodeId),
    Changed(NodeId),
    Restacked(NodeId),
}

impl Why {
    /// The node whose painting this is about.
    pub fn node(self) -> NodeId {
        match self {
            Self::Added(node)
            | Self::Removed(node)
            | Self::Faded(node)
            | Self::Changed(node)
            | Self::Restacked(node) => node,
        }
    }
}

struct Compare<'a> {
    old: &'a Seen,
    new: &'a Seen,
    moved: Option<Moved>,
    needed: Vec<(Rect, Why)>,
}

pub fn changes(old: &Seen, new: &Seen, moved: Option<Moved>) -> Changes {
    let mut compare = Compare {
        old,
        new,
        moved,
        needed: Vec::new(),
    };
    for (key, now) in &new.nodes {
        match old.nodes.get(key) {
            Some(was) => compare.node(key.0, was, now),
            None => {
                for (index, shape) in &now.shapes {
                    for rect in footprint(shape) {
                        compare.need_new(rect, *index, Why::Added(key.0));
                    }
                }
            }
        }
    }
    for (key, was) in &old.nodes {
        if !new.nodes.contains_key(key) {
            for (index, shape) in &was.shapes {
                for rect in footprint(shape) {
                    compare.need_old(rect, *index, Why::Removed(key.0));
                }
            }
        }
    }
    compare.restacked(&old.roots, &new.roots);
    Changes {
        needed: compare.needed,
    }
}

impl Compare<'_> {
    fn landed(&self) -> Option<(Rect, Vec2)> {
        self.moved.map(|moved| (moved.to(), moved.by))
    }

    fn visible_old(&self, index: usize) -> bool {
        self.old.cover.is_none_or(|cover| index >= cover)
    }

    fn visible_new(&self, index: usize) -> bool {
        self.new.cover.is_none_or(|cover| index >= cover)
    }

    fn need(&mut self, rects: impl IntoIterator<Item = Rect>, why: Why) {
        self.needed
            .extend(rects.into_iter().map(|rect| (rect, why)));
    }

    fn outside(&self, rect: Rect) -> Vec<Rect> {
        match self.landed() {
            Some((landed, _)) => paint::uncovered(rect, landed),
            None => vec![rect],
        }
    }

    fn need_old(&mut self, rect: Rect, index: usize, why: Why) {
        self.need(self.outside(rect), why);
        if let Some((landed, by)) = self.landed()
            && self.visible_old(index)
        {
            self.need([rect.translate(by).intersect(landed)], why);
        }
    }

    fn need_new(&mut self, rect: Rect, index: usize, why: Why) {
        self.need(self.outside(rect), why);
        if let Some((landed, _)) = self.landed()
            && self.visible_new(index)
        {
            self.need([rect.intersect(landed)], why);
        }
    }

    fn node(&mut self, id: NodeId, was: &Node, now: &Node) {
        // Where the shapes were and where they are, apart: a node far from where it was (one drawn
        // by a `Replica` until now) changed nothing between the two.
        let reach = |shapes: &[(usize, Shape)]| {
            shapes.iter().fold(Rect::NOTHING, |reach, (_, shape)| {
                reach.union(bounds(shape))
            })
        };
        if was.fades != now.fades {
            for reach in [reach(&was.shapes), reach(&now.shapes)] {
                for fade in fade_changes(&was.fades, &now.fades) {
                    let rects = self.outside(fade.intersect(reach));
                    self.need(rects, Why::Faded(id));
                }
            }
        }
        for rect in shape_changes(&was.shapes, &now.shapes, |old, new| old.same_look(new)) {
            let rects = self.outside(rect);
            self.need(rects, Why::Changed(id));
        }
        if let Some((landed, by)) = self.landed() {
            let shifted: Vec<(usize, Shape)> = was
                .shapes
                .iter()
                .filter(|(index, _)| self.visible_old(*index))
                .map(|(index, shape)| (*index, placed_shape(shape, by, Rect::EVERYTHING)))
                .collect();
            let shown: Vec<(usize, Shape)> = now
                .shapes
                .iter()
                .filter(|(index, _)| self.visible_new(*index))
                .cloned()
                .collect();
            let shifted_fades: Vec<Masked> = was
                .fades
                .iter()
                .map(|mask| Masked {
                    fade: mask.fade.translate(by),
                    round: mask.round.map(|round| round.translate(by)),
                    ..*mask
                })
                .collect();
            if shifted_fades != now.fades {
                for reach in [reach(&shifted), reach(&shown)] {
                    for fade in fade_changes(&shifted_fades, &now.fades) {
                        self.need([fade.intersect(reach).intersect(landed)], Why::Faded(id));
                    }
                }
            }
            for rect in shape_changes(&shifted, &shown, |old, new| moved_same(old, new, landed)) {
                self.need([rect.intersect(landed)], Why::Changed(id));
            }
        }
        self.restacked(&was.children, &now.children);
    }

    /// A child kept in place whose paint order changed against the others kept in place
    /// needs its rect repainted. A child that moved is repainted where it was and where it
    /// is, which covers wherever its new order against the others could show, so only the
    /// children that stayed are compared, as damage compares them.
    fn restacked(&mut self, was: &[Key], now: &[Key]) {
        let stayed = |key: &Key| self.old.nodes[key].subtree.1 == self.new.nodes[key].subtree.1;
        let positions: HashMap<Key, usize> = was
            .iter()
            .filter(|key| self.new.nodes.contains_key(key) && stayed(key))
            .enumerate()
            .map(|(position, key)| (*key, position))
            .collect();
        let kept: Vec<(Key, usize)> = now
            .iter()
            .filter_map(|key| positions.get(key).map(|position| (*key, *position)))
            .collect();
        let order: Vec<usize> = kept.iter().map(|(_, position)| *position).collect();
        for ((key, _), stays) in kept.iter().zip(increasing(&order)) {
            if stays {
                continue;
            }
            let (index, rect) = self.old.nodes[key].subtree;
            self.need_old(rect, index, Why::Restacked(key.0));
            let (index, rect) = self.new.nodes[key].subtree;
            self.need_new(rect, index, Why::Restacked(key.0));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Masked {
    fade: Fade,
    opacity: f32,
    round: Option<Round>,
}

impl Masked {
    const NONE: Self = Self {
        fade: Fade::NONE,
        opacity: 1.0,
        round: None,
    };

    fn is_none(&self) -> bool {
        self.fade.is_none() && self.opacity >= 1.0 && self.round.is_none()
    }

    fn reach(self, other: Self) -> Vec<Rect> {
        match self.opacity == other.opacity {
            true => {
                let cuts = self.round.into_iter().flat_map(Round::cuts);
                self.fade.bands().into_iter().chain(cuts).collect()
            }
            false => vec![Rect::EVERYTHING],
        }
    }
}

fn fade_changes(was: &[Masked], now: &[Masked]) -> Vec<Rect> {
    let mut changed = Vec::new();
    for index in 0..was.len().max(now.len()) {
        let (old, new) = (was.get(index), now.get(index));
        if old == new {
            continue;
        }
        match (old, new) {
            (Some(old), Some(new)) => {
                changed.extend(old.reach(*new));
                changed.extend(new.reach(*old));
            }
            (Some(mask), None) | (None, Some(mask)) => {
                changed.extend(mask.reach(Masked::NONE));
            }
            (None, None) => {}
        }
    }
    changed
}

fn shape_changes(
    was: &[(usize, Shape)],
    now: &[(usize, Shape)],
    same: impl Fn(&Shape, &Shape) -> bool,
) -> Vec<Rect> {
    let mut changed = Vec::new();
    for index in 0..was.len().max(now.len()) {
        match (was.get(index), now.get(index)) {
            (Some((_, old)), Some((_, new))) if same(old, new) => {}
            (Some((_, old)), Some((_, new))) => match paint::redrawn_in_place(old, new) {
                Some(region) => changed.extend(region.rects().iter().copied()),
                None => changed.extend(footprint(old).into_iter().chain(footprint(new))),
            },
            (Some((_, shape)), None) | (None, Some((_, shape))) => changed.extend(footprint(shape)),
            (None, None) => {}
        }
    }
    changed
}

fn footprint(shape: &Shape) -> Vec<Rect> {
    paint::painted(shape, bounds(shape))
}

/// Whether `old`, placed where the copy carried it, shows what `new` does within `landed`. Its
/// place is the sum of the move and where it was, which can differ from where `new` was laid out
/// in the last bits of an `f32` (607.52 − 98 is 509.52002 against 509.52): a copy carries the
/// pixels exactly, so places within `PLACED` of each other are the same.
fn moved_same(old: &Shape, new: &Shape, landed: Rect) -> bool {
    let uniform = |shape: &Shape| paint::covers(shape, landed);
    // A hole has none.
    let fill = |shape: &Shape| match shape {
        Shape::Rect { color, .. } => Some(*color),
        _ => None,
    };
    let near = |old: &[f32], new: &[f32]| {
        old.len() == new.len() && old.iter().zip(new).all(|(old, new)| same_place(*old, *new))
    };
    let corners = |rect: Rect| [rect.min.x, rect.min.y, rect.max.x, rect.max.y];
    let ((old_place, old_look), (new_place, new_look)) = (placement(old), placement(new));
    (uniform(old) && uniform(new) && fill(old) == fill(new))
        || (old_look.same_look(&new_look)
            && near(&old_place, &new_place)
            && near(
                &corners(clip_of(old).intersect(landed)),
                &corners(clip_of(new).intersect(landed)),
            ))
}

/// How far apart, in points, two places are still the same place (`moved_same`), near the
/// origin; further out, a few of an `f32`'s steps at that distance.
const PLACED: f32 = 1.0 / 1024.0;

/// Whether two coordinates of a place are the same within what adding a move to one can lose:
/// `PLACED`, or four steps of an `f32` at their size, whichever is more. Equal ones are the same
/// however large, an unbounded clip's infinite edges among them.
fn same_place(old: f32, new: f32) -> bool {
    let size = old.abs().max(new.abs());
    old == new || (old - new).abs() <= PLACED.max(size * f32::EPSILON * 4.0)
}

/// The coordinates that place `shape`, and `shape` with each at zero and unclipped, so two
/// shapes alike but for their place compare the same.
fn placement(shape: &Shape) -> (Vec<f32>, Shape) {
    let mut shape = unclipped(shape);
    let mut place = Vec::new();
    let mut take = |point: &mut Pos2| {
        place.extend([point.x, point.y]);
        *point = Pos2::ZERO;
    };
    match &mut shape {
        Shape::Rect { rect, rotation, .. }
        | Shape::Image { rect, rotation, .. }
        | Shape::Punch { rect, rotation, .. } => {
            take(&mut rect.min);
            take(&mut rect.max);
            take(&mut rotation.pivot);
        }
        Shape::Text {
            origin, rotation, ..
        } => {
            take(origin);
            take(&mut rotation.pivot);
        }
        Shape::Line { from, to, .. } => {
            take(from);
            take(to);
        }
        Shape::Drawing { rect, .. } => {
            take(&mut rect.min);
            take(&mut rect.max);
        }
        Shape::Path {
            offset, rotation, ..
        } => {
            take(&mut (Pos2::ZERO + *offset));
            *offset = Vec2::ZERO;
            take(&mut rotation.pivot);
        }
    }
    (place, shape)
}

fn unclipped(shape: &Shape) -> Shape {
    let mut shape = shape.clone();
    *beui_core::context::shape_clip(&mut shape) = Rect::EVERYTHING;
    shape
}

fn clip_of(shape: &Shape) -> Rect {
    *beui_core::context::shape_clip(&mut shape.clone())
}

fn increasing(order: &[usize]) -> Vec<bool> {
    let mut tails: Vec<usize> = Vec::new();
    let mut ends: Vec<usize> = Vec::new();
    let mut previous = vec![None; order.len()];
    for (index, value) in order.iter().enumerate() {
        let at = tails.partition_point(|tail| tail < value);
        if at > 0 {
            previous[index] = Some(ends[at - 1]);
        }
        match at == tails.len() {
            true => {
                tails.push(*value);
                ends.push(index);
            }
            false => {
                tails[at] = *value;
                ends[at] = index;
            }
        }
    }
    let mut kept = vec![false; order.len()];
    let mut current = ends.last().copied();
    while let Some(index) = current {
        kept[index] = true;
        current = previous[index];
    }
    kept
}

pub fn covered(rect: Rect, region: &Region, pixels_per_point: f32) -> bool {
    let Some(rect) = pixels(rect, pixels_per_point) else {
        return true;
    };
    let mut left = vec![rect];
    for damaged in region.rects() {
        let Some(damaged) = pixels(*damaged, pixels_per_point) else {
            continue;
        };
        left = left
            .into_iter()
            .flat_map(|rect| paint::uncovered(rect, damaged))
            .collect();
    }
    left.iter().all(|rect| !rect.is_positive())
}

const ROUNDING: f32 = 1.0e-3;

fn pixels(rect: Rect, pixels_per_point: f32) -> Option<Rect> {
    if !rect.is_positive() {
        return None;
    }
    let pixels = Rect::from_min_max(
        Pos2::new(
            (rect.min.x * pixels_per_point + ROUNDING).floor(),
            (rect.min.y * pixels_per_point + ROUNDING).floor(),
        ),
        Pos2::new(
            (rect.max.x * pixels_per_point - ROUNDING).ceil(),
            (rect.max.y * pixels_per_point - ROUNDING).ceil(),
        ),
    );
    pixels.is_positive().then_some(pixels)
}

pub fn changed_area(old: &Seen, new: &Seen) -> Region {
    let key = |shape: &Shape| {
        let rect = bounds(shape);
        (
            std::mem::discriminant(shape),
            [rect.min.x, rect.min.y, rect.max.x, rect.max.y].map(f32::to_bits),
        )
    };
    let mut held: HashMap<_, Vec<&Shape>> = HashMap::default();
    for shape in old.shapes() {
        held.entry(key(shape)).or_default().push(shape);
    }
    let mut changed = Region::NOTHING;
    for shape in new.shapes() {
        let bucket = held.entry(key(shape)).or_default();
        match bucket.iter().position(|old| old.same_look(shape)) {
            Some(at) => {
                bucket.swap_remove(at);
            }
            None => changed.add(bounds(shape)),
        }
    }
    for shape in held.into_values().flatten() {
        changed.add(bounds(shape));
    }
    changed
}

#[cfg(test)]
mod tests;
