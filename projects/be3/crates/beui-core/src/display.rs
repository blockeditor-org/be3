use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::context::scale_shape;
use crate::damage::with_edge;
use crate::fade::Fade;
use crate::filter::Filter;
use crate::node::SpaceId;
use crate::painter::{Shape, placed_shape};
use crate::round::Round;
use beui_types::NodeId;
use beui_types::{Rect, Vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group {
    Transform {
        offset: Vec2,
        scale: f32,
    },
    Clip(Rect),
    /// Clips what it holds to a rect with round corners, or a turned one. What draws itself on the
    /// GPU (`Shape::Drawing`) it clips to the rect around that.
    Round(Round),
    Scroll {
        space: SpaceId,
        viewport: Rect,
        offset: Vec2,
        scale: f32,
        raster: f32,
    },
    /// Fades what it holds: toward the edges `fade` names, shape by shape, and
    /// by `opacity` as one group, composited offscreen first so overlapping
    /// shapes inside do not show through each other.
    Mask {
        space: SpaceId,
        fade: Fade,
        opacity: f32,
    },
    Filter(Filter),
}

impl Group {
    /// Whether what it holds is drawn as a whole and then shown through: in a layer of its own.
    fn translucent(&self) -> bool {
        matches!(self, Self::Mask { opacity, .. } if (0.0..1.0).contains(opacity) && *opacity > 0.0)
    }

    fn faded(&self) -> bool {
        matches!(self, Self::Mask { fade, .. } if fade.widths.iter().any(|width| *width > 0.0))
    }

    /// Where what paints in `rect` inside the group paints outside it.
    pub fn place(&self, rect: Rect) -> Rect {
        let scaled = |scale: f32| with_edge(rect.scaled(scale), scale);
        match *self {
            Self::Transform { offset, scale } => scaled(scale).translate(offset),
            Self::Clip(clip) => rect.intersect(clip),
            Self::Round(round) => rect.intersect(round.bounds()),
            Self::Scroll {
                viewport,
                offset,
                scale,
                ..
            } => scaled(scale).translate(offset).intersect(viewport),
            Self::Mask { .. } => rect,
            Self::Filter(filter) => match filter.blur > 0.0 && rect.is_positive() {
                true => rect.union(rect.expand(filter.blur * 3.0).intersect(filter.region)),
                false => rect,
            },
        }
    }

    pub fn same_place(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Scroll {
                    space, viewport, ..
                },
                Self::Scroll {
                    space: other_space,
                    viewport: other_viewport,
                    ..
                },
            ) => space == other_space && viewport == other_viewport,
            (Self::Mask { space, .. }, Self::Mask { space: other, .. }) => space == other,
            _ => self == other,
        }
    }

    pub fn place_shape(&self, shape: &mut Shape) {
        match *self {
            Self::Transform { offset, scale } => {
                if scale != 1.0 {
                    scale_shape(shape, scale);
                }
                *shape = placed_shape(shape, offset, Rect::EVERYTHING);
            }
            Self::Clip(clip) => {
                let held = crate::context::shape_clip(shape);
                *held = held.intersect(clip);
            }
            Self::Round(round) => {
                let held = crate::context::shape_clip(shape);
                *held = held.intersect(round.bounds());
            }
            Self::Scroll {
                viewport,
                offset,
                scale,
                ..
            } => {
                if scale != 1.0 {
                    scale_shape(shape, scale);
                }
                *shape = placed_shape(shape, offset, viewport);
            }
            Self::Mask { .. } | Self::Filter(_) => {}
        }
    }

    fn place_round(&self, round: Round) -> Round {
        match *self {
            Self::Transform { offset, scale } | Self::Scroll { offset, scale, .. } => {
                round.scaled(scale, offset)
            }
            Self::Clip(_) | Self::Round(_) | Self::Mask { .. } | Self::Filter(_) => round,
        }
    }

    pub fn place_fade(&self, fade: Fade) -> Fade {
        match *self {
            Self::Transform { offset, scale } | Self::Scroll { offset, scale, .. } => {
                fade.scaled(scale, offset)
            }
            Self::Mask { fade: mask, .. } => mask.within(fade),
            Self::Clip(_) | Self::Round(_) | Self::Filter(_) => fade,
        }
    }
}

/// What renderers made of a drawing's own shapes, kept with it: shared by the displays that draw the
/// same shapes over other children, and gone with the last of them.
#[derive(Clone, Default)]
pub struct Kept(Rc<RefCell<Option<Box<dyn Any>>>>);

impl Kept {
    /// Has `act` read or change what is kept, a `T` in every call.
    pub fn with<T: Default + 'static, R>(&self, act: impl FnOnce(&mut T) -> R) -> R {
        let mut kept = self.0.borrow_mut();
        let kept = kept.get_or_insert_with(|| Box::new(T::default()));
        act(kept.downcast_mut().expect("renderers keep one type"))
    }
}

pub struct Display {
    pub document: u64,
    pub node: NodeId,
    pub kept: Kept,
    pub shapes: Rc<[Shape]>,
    pub parts: Box<[Part]>,
    pub bounds: Rect,
    pub count: usize,
    /// Whether it or a display below it holds a translucent group.
    pub translucent: bool,
    /// Whether it or a display below it fades at an edge or holds a rounded or turned hole.
    pub ragged: bool,
}

pub enum Part {
    Shapes {
        start: u32,
        end: u32,
        bounds: Rect,
    },
    Child(NodeId, Vec2, Rc<Display>),
    /// What a node drew before, as it was: it stands for no node, and nothing changes it.
    Picture(Vec2, Rc<Display>),
    Group(Group, Box<[Part]>),
}

impl Part {
    pub fn bounds(&self) -> Rect {
        match self {
            Self::Shapes { bounds, .. } => *bounds,
            Self::Child(_, at, display) | Self::Picture(at, display) => {
                display.bounds.translate(*at)
            }
            Self::Group(group, parts) => group.place(bounds_of(parts)),
        }
    }
}

pub fn bounds_of(parts: &[Part]) -> Rect {
    parts
        .iter()
        .fold(Rect::NOTHING, |bounds, part| bounds.union(part.bounds()))
}

fn count_of(parts: &[Part]) -> usize {
    parts
        .iter()
        .map(|part| match part {
            Part::Shapes { start, end, .. } => (end - start) as usize,
            Part::Child(_, _, display) | Part::Picture(_, display) => display.count,
            Part::Group(_, parts) => count_of(parts),
        })
        .sum()
}

fn translucent(parts: &[Part]) -> bool {
    parts.iter().any(|part| match part {
        Part::Shapes { .. } => false,
        Part::Child(_, _, display) | Part::Picture(_, display) => display.translucent,
        Part::Group(group, parts) => group.translucent() || translucent(parts),
    })
}

fn ragged(parts: &[Part], shapes: &[Shape]) -> bool {
    parts.iter().any(|part| match part {
        Part::Shapes { start, end, .. } => shapes[*start as usize..*end as usize]
            .iter()
            .any(ragged_hole),
        Part::Child(_, _, display) | Part::Picture(_, display) => display.ragged,
        Part::Group(group, parts) => group.faded() || ragged(parts, shapes),
    })
}

fn ragged_hole(shape: &Shape) -> bool {
    matches!(shape, Shape::Punch { corner_radius, rotation, .. }
        if *corner_radius > 0.0 || rotation.turns())
}

impl Display {
    pub fn new(document: u64, node: NodeId, shapes: Vec<Shape>, parts: Vec<Part>) -> Self {
        Self {
            document,
            node,
            kept: Kept::default(),
            ragged: ragged(&parts, &shapes),
            shapes: shapes.into(),
            bounds: bounds_of(&parts),
            count: count_of(&parts),
            translucent: translucent(&parts),
            parts: parts.into_boxed_slice(),
        }
    }

    pub fn with_children(&self, child: &impl Fn(NodeId) -> Option<Rc<Display>>) -> Option<Self> {
        let parts = rechilded(&self.parts, child)?;
        Some(Self {
            document: self.document,
            node: self.node,
            kept: self.kept.clone(),
            shapes: Rc::clone(&self.shapes),
            bounds: bounds_of(&parts),
            count: count_of(&parts),
            translucent: translucent(&parts),
            ragged: ragged(&parts, &self.shapes),
            parts,
        })
    }

    /// This display with `shapes` for its own, each at the place of the one it stands for, and
    /// what `child` gives for its children.
    pub(crate) fn redrawn(
        &self,
        shapes: Rc<[Shape]>,
        child: &impl Fn(NodeId) -> Option<Rc<Display>>,
    ) -> Self {
        let parts = rechilded(&self.parts, child).unwrap_or_else(|| copied(&self.parts));
        Self {
            document: self.document,
            node: self.node,
            kept: Kept::default(),
            ragged: ragged(&parts, &shapes),
            shapes,
            bounds: bounds_of(&parts),
            count: self.count,
            translucent: translucent(&parts),
            parts,
        }
    }

    pub fn children(&self) -> Vec<(NodeId, Vec2, &Rc<Display>)> {
        let mut children = Vec::new();
        collect_children(&self.parts, &mut children);
        children
    }

    pub fn flatten(&self, at: Vec2, into: &mut Vec<Shape>) {
        let mut faded = Vec::new();
        self.flatten_faded(at, &mut faded);
        Flat::shapes(faded, into);
    }

    pub fn flatten_faded(&self, at: Vec2, into: &mut Vec<Flat>) {
        self.flatten_within(at, Rect::EVERYTHING, Fade::NONE, into);
    }

    fn flatten_within(&self, at: Vec2, clip: Rect, fade: Fade, into: &mut Vec<Flat>) {
        self.flatten_parts(&self.parts, at, clip, fade, into);
    }

    fn flatten_parts(
        &self,
        parts: &[Part],
        at: Vec2,
        clip: Rect,
        fade: Fade,
        into: &mut Vec<Flat>,
    ) {
        for part in parts {
            match part {
                Part::Shapes { start, end, .. } => {
                    for shape in &self.shapes[*start as usize..*end as usize] {
                        push_shown(into, placed_shape(shape, at, clip), fade);
                    }
                }
                Part::Child(_, translation, display) | Part::Picture(translation, display) => {
                    display.flatten_within(at + *translation, clip, fade, into);
                }
                Part::Group(group, inner) => match *group {
                    Group::Clip(rect) => self.flatten_parts(
                        inner,
                        at,
                        clip.intersect(rect.translate(at)),
                        fade,
                        into,
                    ),
                    Group::Round(round) => {
                        let round = round.translate(at);
                        let clip = clip.intersect(round.bounds());
                        let mut held = Vec::new();
                        self.flatten_parts(inner, at, clip, fade, &mut held);
                        push_round(into, round, held);
                    }
                    Group::Scroll {
                        viewport,
                        offset,
                        scale: 1.0,
                        ..
                    } => self.flatten_parts(
                        inner,
                        at + offset,
                        clip.intersect(viewport.translate(at)),
                        fade,
                        into,
                    ),
                    Group::Scroll {
                        viewport,
                        offset,
                        scale,
                        ..
                    } => {
                        let clip = clip.intersect(viewport.translate(at));
                        self.flatten_scaled(inner, at + offset, scale, clip, fade, into);
                    }
                    Group::Transform { offset, scale: 1.0 } => {
                        self.flatten_parts(inner, at + offset, clip, fade, into)
                    }
                    Group::Transform { offset, scale } => {
                        self.flatten_scaled(inner, at + offset, scale, clip, fade, into);
                    }
                    Group::Mask {
                        fade: mask,
                        opacity,
                        ..
                    } => {
                        let fade = fade.within(mask.translate(at));
                        let mut grouped = Vec::new();
                        self.flatten_parts(inner, at, clip, fade, &mut grouped);
                        push_group(into, opacity, grouped);
                    }
                    Group::Filter(_) => self.flatten_parts(inner, at, clip, fade, into),
                },
            }
        }
    }

    fn flatten_scaled(
        &self,
        parts: &[Part],
        at: Vec2,
        scale: f32,
        clip: Rect,
        fade: Fade,
        into: &mut Vec<Flat>,
    ) {
        let mut scaled = Vec::new();
        self.flatten_parts(parts, Vec2::ZERO, Rect::EVERYTHING, Fade::NONE, &mut scaled);
        Flat::placed(
            scaled,
            into,
            &mut |mut shape, inner| {
                scale_shape(&mut shape, scale);
                (
                    placed_shape(&shape, at, clip),
                    fade.within(inner.scaled(scale, at)),
                )
            },
            &|round| round.scaled(scale, at),
        );
    }

    pub fn same_tree(&self, other: &Self) -> bool {
        same_parts(self, &self.parts, other, &other.parts)
    }
}

/// A window's shapes in paint order, each with the edge fade it is drawn
/// under, the groups an opacity composites as one, and what a `Round` clips.
#[derive(Clone)]
pub enum Flat {
    Shape(Shape, Fade),
    Group(f32, Vec<Flat>),
    Round(Round, Vec<Flat>),
}

impl Flat {
    pub fn shapes(items: Vec<Flat>, into: &mut Vec<Shape>) {
        for item in items {
            match item {
                Self::Shape(shape, _) => into.push(shape),
                Self::Group(_, inner) | Self::Round(_, inner) => Self::shapes(inner, into),
            }
        }
    }

    fn placed(
        items: Vec<Flat>,
        into: &mut Vec<Flat>,
        place: &mut impl FnMut(Shape, Fade) -> (Shape, Fade),
        place_round: &impl Fn(Round) -> Round,
    ) {
        for item in items {
            match item {
                Self::Shape(shape, fade) => {
                    let (shape, fade) = place(shape, fade);
                    push_shown(into, shape, fade);
                }
                Self::Group(opacity, inner) => {
                    let mut grouped = Vec::new();
                    Self::placed(inner, &mut grouped, place, place_round);
                    push_group(into, opacity, grouped);
                }
                Self::Round(round, inner) => {
                    let mut held = Vec::new();
                    Self::placed(inner, &mut held, place, place_round);
                    push_round(into, place_round(round), held);
                }
            }
        }
    }
}

fn push_shown(into: &mut Vec<Flat>, shape: Shape, fade: Fade) {
    if crate::damage::bounds(&shape).is_positive() || matches!(shape, Shape::Drawing { .. }) {
        into.push(Flat::Shape(shape, fade));
    }
}

fn push_group(into: &mut Vec<Flat>, opacity: f32, grouped: Vec<Flat>) {
    match opacity >= 1.0 {
        true => into.extend(grouped),
        false if grouped.is_empty() || opacity <= 0.0 => {}
        false => into.push(Flat::Group(opacity, grouped)),
    }
}

fn push_round(into: &mut Vec<Flat>, round: Round, held: Vec<Flat>) {
    if !held.is_empty() {
        into.push(Flat::Round(round, held));
    }
}

fn same_parts(left: &Display, parts: &[Part], right: &Display, others: &[Part]) -> bool {
    parts.len() == others.len()
        && parts.iter().zip(others).all(|pair| match pair {
            (
                Part::Shapes { start, end, .. },
                Part::Shapes {
                    start: other_start,
                    end: other_end,
                    ..
                },
            ) => {
                let shapes = &left.shapes[*start as usize..*end as usize];
                let other = &right.shapes[*other_start as usize..*other_end as usize];
                shapes.len() == other.len()
                    && shapes
                        .iter()
                        .zip(other)
                        .all(|(shape, other)| shape.same_look(other))
            }
            (Part::Child(id, at, display), Part::Child(other_id, other_at, other)) => {
                id == other_id && at == other_at && display.same_tree(other)
            }
            (Part::Picture(at, display), Part::Picture(other_at, other)) => {
                at == other_at && display.same_tree(other)
            }
            (Part::Group(group, inner), Part::Group(other_group, other_inner)) => {
                group == other_group && same_parts(left, inner, right, other_inner)
            }
            _ => false,
        })
}

fn rechilded(
    parts: &[Part],
    child: &impl Fn(NodeId) -> Option<Rc<Display>>,
) -> Option<Box<[Part]>> {
    let mut changed = false;
    let mut rebuilt = Vec::with_capacity(parts.len());
    for part in parts {
        rebuilt.push(match part {
            Part::Shapes { start, end, bounds } => Part::Shapes {
                start: *start,
                end: *end,
                bounds: *bounds,
            },
            Part::Picture(at, display) => Part::Picture(*at, Rc::clone(display)),
            Part::Child(id, at, display) => {
                let current = child(*id).unwrap_or_else(|| Rc::clone(display));
                changed |= !Rc::ptr_eq(&current, display);
                Part::Child(*id, *at, current)
            }
            Part::Group(group, inner) => match rechilded(inner, child) {
                Some(inner) => {
                    changed = true;
                    Part::Group(*group, inner)
                }
                None => Part::Group(*group, copied(inner)),
            },
        });
    }
    changed.then(|| rebuilt.into_boxed_slice())
}

fn copied(parts: &[Part]) -> Box<[Part]> {
    parts
        .iter()
        .map(|part| match part {
            Part::Shapes { start, end, bounds } => Part::Shapes {
                start: *start,
                end: *end,
                bounds: *bounds,
            },
            Part::Child(id, at, display) => Part::Child(*id, *at, Rc::clone(display)),
            Part::Picture(at, display) => Part::Picture(*at, Rc::clone(display)),
            Part::Group(group, inner) => Part::Group(*group, copied(inner)),
        })
        .collect()
}

fn collect_children<'a>(parts: &'a [Part], into: &mut Vec<(NodeId, Vec2, &'a Rc<Display>)>) {
    for part in parts {
        match part {
            Part::Shapes { .. } | Part::Picture(..) => {}
            Part::Child(id, at, display) => into.push((*id, *at, display)),
            Part::Group(_, inner) => collect_children(inner, into),
        }
    }
}

#[derive(Clone)]
pub enum Layer {
    Shape(Shape),
    Display(Vec2, Rc<Display>),
    Group(Group, Rc<[Layer]>),
}

impl Layer {
    /// Whether a translucent group shows anywhere in it, damaged or not.
    pub fn translucent(&self) -> bool {
        match self {
            Self::Shape(_) => false,
            Self::Display(_, display) => display.translucent,
            Self::Group(group, layers) => {
                group.translucent() || layers.iter().any(Self::translucent)
            }
        }
    }

    /// Whether it fades at an edge or holds a rounded or turned hole anywhere, damaged or not.
    pub fn ragged(&self) -> bool {
        match self {
            Self::Shape(shape) => ragged_hole(shape),
            Self::Display(_, display) => display.ragged,
            Self::Group(group, layers) => group.faded() || layers.iter().any(Self::ragged),
        }
    }

    pub fn bounds(&self) -> Rect {
        match self {
            Self::Shape(shape) => crate::damage::bounds(shape),
            Self::Display(at, display) => display.bounds.translate(*at),
            Self::Group(group, layers) => group.place(
                layers
                    .iter()
                    .fold(Rect::NOTHING, |bounds, layer| bounds.union(layer.bounds())),
            ),
        }
    }

    pub fn flatten(&self, into: &mut Vec<Shape>) {
        let mut faded = Vec::new();
        self.flatten_faded(&mut faded);
        Flat::shapes(faded, into);
    }

    pub fn flatten_faded(&self, into: &mut Vec<Flat>) {
        match self {
            Self::Shape(shape) => into.push(Flat::Shape(shape.clone(), Fade::NONE)),
            Self::Display(at, display) => display.flatten_faded(*at, into),
            Self::Group(group, layers) => {
                let mut inner = Vec::new();
                for layer in layers.iter() {
                    layer.flatten_faded(&mut inner);
                }
                let mut placed = Vec::new();
                Flat::placed(
                    inner,
                    &mut placed,
                    &mut |mut shape, fade| {
                        group.place_shape(&mut shape);
                        (shape, group.place_fade(fade))
                    },
                    &|round| group.place_round(round),
                );
                match *group {
                    Group::Mask { opacity, .. } => push_group(into, opacity, placed),
                    Group::Round(round) => push_round(into, round, placed),
                    _ => into.extend(placed),
                }
            }
        }
    }

    pub fn filters(&self, into: &mut Vec<Filter>) {
        if let Self::Group(group, layers) = self {
            if let Group::Filter(filter) = group {
                into.push(*filter);
            }
            for layer in layers.iter() {
                layer.filters(into);
            }
        }
    }
}

pub fn flatten(layers: &[Layer]) -> Vec<Shape> {
    let mut shapes = Vec::new();
    Flat::shapes(flatten_faded(layers), &mut shapes);
    shapes
}

pub fn flatten_faded(layers: &[Layer]) -> Vec<Flat> {
    let mut shapes = Vec::new();
    for layer in layers {
        layer.flatten_faded(&mut shapes);
    }
    shapes
}

pub fn filters(layers: &[Layer]) -> Vec<Filter> {
    let mut filters = Vec::new();
    for layer in layers {
        layer.filters(&mut filters);
    }
    filters
}
