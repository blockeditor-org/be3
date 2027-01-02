//! What a context records as its documents paint a frame: the layers they show, the groups
//! (clips, transforms, filters) around them, the frame of each node painting now, the damage and
//! moves they report, and what the frame before was painted at. `Context` routes what is drawn
//! into another window there and reports what settling the moves decides.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use be_lib_stable_hash::HashSet;
use beui_types::{NodeId, Rect, Vec2, WindowId};

use crate::damage;
use crate::display::{Display, Group, Layer, Part};
use crate::filter::Filter;
use crate::frame_output::Moved;
use crate::paint::{Item, Recording};
use crate::painter::{Scope, Shape};

#[derive(Default)]
pub(crate) struct PaintRecorder {
    pub(crate) layers: RefCell<Vec<Layer>>,
    /// Where each group being recorded starts among `layers`.
    grouping: RefCell<Vec<usize>>,
    /// The node painting now, innermost last.
    stack: RefCell<Vec<PaintFrame>>,
    pub(crate) space_read: Cell<bool>,
    pub(crate) verifying: Cell<bool>,
    pub(crate) damage: RefCell<Vec<Rect>>,
    moves: RefCell<Vec<ReportedMove>>,
    /// The part of the main window documents showed their painting in this frame.
    pub(crate) shown: Cell<Option<Rect>>,
    pub(crate) previous: RefCell<Option<Previous>>,
}

/// How far the recording had got (`PaintRecorder::mark`): what was recorded since is what a
/// group around it holds.
#[derive(Clone, Copy)]
pub(crate) struct Mark {
    pub(crate) layers: usize,
    damage: usize,
    pub(crate) moves: usize,
}

/// What settling the frame's moves decided (`PaintRecorder::settle`): the one move copied, if
/// any, and the damage to report for what is painted again.
pub(crate) struct Settled {
    pub(crate) moved: Option<Moved>,
    pub(crate) damage: Vec<Rect>,
}

impl PaintRecorder {
    pub(crate) fn begin_frame(&self) {
        self.layers.borrow_mut().clear();
        self.grouping.borrow_mut().clear();
        self.stack.borrow_mut().clear();
        self.damage.borrow_mut().clear();
        self.moves.borrow_mut().clear();
    }

    pub(crate) fn mark(&self) -> Mark {
        Mark {
            layers: self.layers.borrow().len(),
            damage: self.damage.borrow().len(),
            moves: self.moves.borrow().len(),
        }
    }

    /// Changes the damage reported since `mark` with `change`.
    pub(crate) fn change_damage_since(&self, mark: Mark, change: impl Fn(Rect) -> Rect) {
        for rect in self.damage.borrow_mut().iter_mut().skip(mark.damage) {
            *rect = change(*rect);
        }
    }

    /// Takes back the moves reported since `moves`, answering where each landed, to be
    /// painted again there.
    pub(crate) fn unmove(&self, moves: usize) -> Vec<Rect> {
        self.moves
            .borrow_mut()
            .drain(moves..)
            .map(|unmoved| unmoved.moved.to())
            .collect()
    }

    /// Enters the painting of `id` (None: measuring what is painted), with the repaint delay
    /// asked outside it.
    pub(crate) fn push_frame(&self, id: Option<NodeId>, outer_delay: Duration) {
        self.stack.borrow_mut().push(PaintFrame {
            id,
            items: Vec::new(),
            bounds: Rect::NOTHING,
            delay: Duration::MAX,
            outer_delay,
        });
    }

    pub(crate) fn pop_frame(&self) -> PaintFrame {
        self.stack
            .borrow_mut()
            .pop()
            .expect("a painted node was entered")
    }

    /// Notes that what paints now asks to be painted again after `delay`.
    pub(crate) fn note_delay(&self, delay: Duration) {
        if let Some(frame) = self.stack.borrow_mut().last_mut() {
            frame.delay = frame.delay.min(delay);
        }
    }

    pub(crate) fn paint_child(&self, scope: &Option<Rc<Scope>>, id: NodeId, at: Vec2) {
        self.record(scope, Recording::Child(id, at));
    }

    pub(crate) fn paint_picture(&self, scope: &Option<Rc<Scope>>, display: &Rc<Display>, at: Vec2) {
        self.record(scope, Recording::Picture(Rc::clone(display), at));
    }

    fn record(&self, scope: &Option<Rc<Scope>>, recording: Recording) {
        if let Some(frame) = self.stack.borrow_mut().last_mut()
            && frame.id.is_some()
        {
            frame.items.push(Item {
                scope: scope.clone(),
                recording,
            });
        }
    }

    pub(crate) fn push_in(&self, scope: &Option<Rc<Scope>>, shape: Shape) {
        let mut stack = self.stack.borrow_mut();
        if let Some(frame) = stack.last_mut()
            && frame.id.is_some()
        {
            if damage::bounds(&shape).is_positive() || matches!(shape, Shape::Drawing { .. }) {
                frame.items.push(Item {
                    scope: scope.clone(),
                    recording: Recording::Shape(shape),
                });
            }
            return;
        }
        // Outside a document each shape is placed by itself, and clipped where a rect is not enough.
        let mut layer = Layer::Shape(shape);
        for scope in Scope::chain(scope).into_iter().rev() {
            layer = match (layer, scope.group) {
                (Layer::Shape(mut shape), group) if !matches!(group, Group::Round(_)) => {
                    group.place_shape(&mut shape);
                    Layer::Shape(shape)
                }
                (layer, group) => Layer::Group(group, Rc::new([layer])),
            };
        }
        if let Some(frame) = stack.last_mut() {
            frame.bounds = frame.bounds.union(layer.bounds());
        }
        drop(stack);
        self.layers.borrow_mut().push(layer);
    }

    /// Records `content` as a group, so a filter inside it applies to what it painted.
    pub(crate) fn grouping<R>(&self, layers: usize, content: impl FnOnce() -> R) -> R {
        self.grouping.borrow_mut().push(layers);
        let result = content();
        self.grouping.borrow_mut().pop();
        result
    }

    /// Puts the layers recorded since `layers` in `group`.
    pub(crate) fn group_since(&self, layers: usize, group: Group) {
        let mut held = self.layers.borrow_mut();
        let inner: Rc<[Layer]> = held.drain(layers..).collect();
        if !inner.is_empty() {
            held.push(Layer::Group(group, inner));
        }
    }

    /// Applies `filter` to what the group recording now painted so far.
    pub(crate) fn apply_filter(&self, filter: Filter) {
        let from = self.grouping.borrow().last().copied().unwrap_or(0);
        self.group_since(from, Group::Filter(filter));
    }

    /// Records a move of the main window's painting, with the damage its document reported
    /// for itself since `reported`.
    pub(crate) fn record_move(&self, moved: Moved, roots: Vec<Rc<Display>>, reported: Mark) {
        let own_damage = reported.damage..self.damage.borrow().len();
        self.moves.borrow_mut().push(ReportedMove {
            moved,
            roots,
            own_damage,
        });
    }

    /// The one move this frame copies, if it may: what other documents and shapes paint under
    /// it would move with the copy, so none may; what they paint over it, and what they
    /// damaged in it, is painted again where it is and where the copy carried it. Any other
    /// move is painted again where it landed.
    pub(crate) fn settle(&self, layers: &[Layer], pixels_per_point: f32) -> Settled {
        let moves = std::mem::take(&mut *self.moves.borrow_mut());
        let settled = match moves.as_slice() {
            [only] if only.moved.whole_pixels(pixels_per_point) => {
                let area = only.moved.from.union(only.moved.to());
                let mut others = Others::default();
                around(layers, &only.roots, &mut others.around);
                others.layers(layers, &only.roots, area);
                (!others.below).then_some((only, others.above))
            }
            _ => None,
        };
        let Some((only, above)) = settled else {
            return Settled {
                moved: None,
                damage: moves.iter().map(|unmoved| unmoved.moved.to()).collect(),
            };
        };
        let Moved { from, by } = only.moved;
        let to = only.moved.to();
        let reported = self.damage.borrow().clone();
        let foreign = reported
            .iter()
            .enumerate()
            .filter(|(index, _)| !only.own_damage.contains(index))
            .map(|(_, rect)| *rect);
        let carried: Vec<Rect> = above
            .iter()
            .copied()
            .chain(foreign)
            .map(|rect| rect.intersect(from).translate(by))
            .chain(above.iter().map(|rect| rect.intersect(to)))
            .collect();
        Settled {
            moved: Some(only.moved),
            damage: carried,
        }
    }

    /// Shows `painting` in the main window, within `within`.
    pub(crate) fn show(&self, painting: &[(Rc<Display>, Vec2)], within: Rect) {
        let shown = self.shown.get();
        self.shown
            .set(Some(shown.map_or(within, |shown| shown.union(within))));
        self.layers.borrow_mut().extend(
            painting
                .iter()
                .map(|(display, at)| Layer::Display(*at, Rc::clone(display))),
        );
    }
}

/// What the frame before was painted at: its scales and filters, which damage what they
/// change.
pub(crate) struct Previous {
    pub(crate) pixels_per_point: f32,
    pub(crate) windows: Vec<(WindowId, f32)>,
    pub(crate) filters: Vec<Filter>,
}

/// A node painting now (`PaintRecorder::push_frame`): what it recorded, the bounds of what it
/// painted, and when it asked to be painted again.
pub(crate) struct PaintFrame {
    id: Option<NodeId>,
    pub(crate) items: Vec<Item>,
    pub(crate) bounds: Rect,
    pub(crate) delay: Duration,
    pub(crate) outer_delay: Duration,
}

/// A move a document reported (`Context::report_move`): the damage it reported for itself
/// just before, by its place among the frame's reported damage.
struct ReportedMove {
    moved: Moved,
    roots: Vec<Rc<Display>>,
    own_damage: std::ops::Range<usize>,
}

/// What a window's layers other than a moved document's paint in the area it moved
/// (`Context::settle_moves`): whether any is under it, and where those over it paint. It reads
/// what they paint by their parts' stored bounds, down to each shape's only where a run of
/// shapes reaches the area: a document's root spans its window, though it paints only part of
/// it.
#[derive(Default)]
struct Others {
    /// The groups around the moved document's layers (`around`).
    around: HashSet<*const Layer>,
    /// Whether the moved document's layers came yet, in painting order.
    passed: bool,
    below: bool,
    above: Vec<Rect>,
}

impl Others {
    fn layers(&mut self, layers: &[Layer], roots: &[Rc<Display>], area: Rect) {
        for layer in layers {
            match layer {
                Layer::Display(_, display)
                    if roots.iter().any(|root| Rc::ptr_eq(root, display)) =>
                {
                    self.passed = true;
                }
                // A group around the moved document: what it does to the document applies to
                // what is copied too, so a filter's region is under it.
                Layer::Group(group, inner) if self.around.contains(&std::ptr::from_ref(layer)) => {
                    if let Group::Filter(filter) = group {
                        self.painted(filter.region, area);
                    }
                    self.layers(inner, roots, area);
                }
                layer if !layer.bounds().intersects(area) => {}
                Layer::Shape(shape) => self.painted(damage::bounds(shape), area),
                Layer::Display(at, display) => self.display(display, *at, Rect::EVERYTHING, area),
                Layer::Group(..) => self.painted(layer.bounds(), area),
            }
        }
    }

    fn display(&mut self, display: &Display, at: Vec2, clip: Rect, area: Rect) {
        if display
            .bounds
            .translate(at)
            .intersect(clip)
            .intersects(area)
        {
            self.parts(display, &display.parts, at, clip, area);
        }
    }

    fn parts(&mut self, display: &Display, parts: &[Part], at: Vec2, clip: Rect, area: Rect) {
        for part in parts {
            if !part.bounds().translate(at).intersect(clip).intersects(area) {
                continue;
            }
            match part {
                Part::Shapes { start, end, .. } => {
                    for shape in &display.shapes[*start as usize..*end as usize] {
                        self.painted(damage::bounds(shape).translate(at).intersect(clip), area);
                    }
                }
                Part::Child(_, translation, child) | Part::Picture(translation, child) => {
                    self.display(child, at + *translation, clip, area);
                }
                Part::Group(Group::Clip(rect), inner) => {
                    self.parts(display, inner, at, clip.intersect(rect.translate(at)), area);
                }
                Part::Group(
                    Group::Scroll {
                        viewport,
                        offset,
                        scale: 1.0,
                        ..
                    },
                    inner,
                ) => self.parts(
                    display,
                    inner,
                    at + *offset,
                    clip.intersect(viewport.translate(at)),
                    area,
                ),
                Part::Group(Group::Transform { offset, scale: 1.0 }, inner) => {
                    self.parts(display, inner, at + *offset, clip, area);
                }
                Part::Group(..) => self.painted(part.bounds().translate(at).intersect(clip), area),
            }
        }
    }

    fn painted(&mut self, rect: Rect, area: Rect) {
        let rect = rect.intersect(area);
        if !rect.is_positive() {
            return;
        }
        match self.passed {
            true => self.above.push(rect),
            false => self.below = true,
        }
    }
}

/// Adds the groups in `layers` that hold any of `roots` to `groups`, visiting each layer once,
/// and returns whether `layers` hold any.
fn around(layers: &[Layer], roots: &[Rc<Display>], groups: &mut HashSet<*const Layer>) -> bool {
    let mut holds = false;
    for layer in layers {
        holds |= match layer {
            Layer::Display(_, display) => roots.iter().any(|root| Rc::ptr_eq(root, display)),
            Layer::Group(_, inner) => {
                let inside = around(inner, roots, groups);
                if inside {
                    groups.insert(std::ptr::from_ref(layer));
                }
                inside
            }
            Layer::Shape(_) => false,
        };
    }
    holds
}
