//! Which punches of a frame need no layer to erase with: those with nothing beneath them, as a
//! sheet of glass on a surface of its own is, and those with one see-through fill alone there, such
//! as the scrim a sheet of the root's own shares its surface with, which is filled around them instead.

use std::rc::Rc;

use beui_core::draw::Turn;
use beui_vello::vello_common::kurbo::{Affine, Shape};
use beui_vello::vello_common::peniko::Fill;

use crate::scene::{self, Item, Painted};
use crate::{Items, Piece, Rounding, Run, Space, Step, joined, overlap, overlaps};

/// How many shapes are looked at for what lies beneath a punch, so that each of many costs no more
/// than a bounded look. Past them, something is taken to lie there.
const LOOKED_AT: usize = 512;

/// What is drawn, in order, before the first thing that ends the scene.
struct Drawn<'a> {
    /// Its step, run and place in the run, but for a group on a layer.
    item: Option<([usize; 3], &'a Space, &'a Item)>,
    reach: [f32; 4],
}

/// Which punch is which, in the document's pixels.
struct Hole {
    rect: [f32; 4],
    radius: f32,
}

/// Leaves out of `steps` the punches with nothing beneath them, and cuts out of the see-through
/// fills beneath others what those erase. Nothing outside `target` shows. `empty` is whether nothing shows before the first step:
/// in a group's layer nothing does.
pub(crate) fn settle(steps: &mut [Step], spaces: &[Space], target: [f32; 4], empty: bool) {
    if empty {
        let changes = changes(steps, spaces, target);
        for ([step, run], changed) in changes {
            if let Step::Runs(runs) = &mut steps[step]
                && let Run::Items { items, .. } = &mut runs[run]
            {
                *items = items.with(changed);
            }
        }
    }
    for step in steps {
        if let Step::Group { steps, .. } = step {
            settle(steps, spaces, target, true);
        }
    }
}

type Changes = Vec<([usize; 2], Vec<(usize, Option<Item>)>)>;

/// What takes the place of which items, by their step and run, in order.
fn changes(steps: &[Step], spaces: &[Space], target: [f32; 4]) -> Changes {
    let punched = steps.iter().any(|step| match step {
        Step::Runs(runs) => runs.iter().any(|run| match run {
            Run::Items { items, .. } => items.iter().any(|item| punch(item).is_some()),
            Run::Drawing(..) => false,
        }),
        Step::Group { .. } | Step::Filter { .. } => false,
    });
    if !punched {
        return Vec::new();
    }
    let drawn = drawn(steps, spaces, target);
    let mut left_out = Vec::new();
    let mut cut: Vec<(usize, Vec<Hole>)> = Vec::new();
    for (at, punched) in drawn.iter().enumerate() {
        let Some((_, space, item)) = punched.item else {
            continue;
        };
        let Some(hole) = punch(item) else {
            continue;
        };
        let area = whole(punched.reach);
        match beneath(&drawn[..at], space, item, area) {
            Some(None) => left_out.push(at),
            // A square one is cut around by the scene itself.
            Some(Some(fill))
                if hole.radius > 0.0 && erases_all(space, item, area, drawn[fill].reach) =>
            {
                let hole = Hole {
                    rect: scene::shifted(hole.rect, space.translation),
                    ..hole
                };
                match cut.iter_mut().find(|(at, _)| *at == fill) {
                    Some((_, holes)) if holes.iter().any(|held| overlaps(held.rect, area)) => {
                        continue;
                    }
                    Some((_, holes)) => holes.push(hole),
                    None => cut.push((fill, vec![hole])),
                }
                left_out.push(at);
            }
            _ => {}
        }
    }
    let mut changed: Vec<([usize; 3], Option<Item>)> = left_out
        .into_iter()
        .map(|at| (at, None))
        .chain(cut.into_iter().map(|(at, holes)| (at, Some(holes))))
        .filter_map(|(at, holes)| {
            let (place, space, item) = drawn[at].item?;
            Some((place, holes.and_then(|holes| around(space, item, &holes))))
        })
        .collect();
    changed.sort_by_key(|(place, _)| *place);
    let mut changes: Changes = Vec::new();
    for ([step, run, at], item) in changed {
        match changes.last_mut() {
            Some((held, changed)) if *held == [step, run] => changed.push((at, item)),
            _ => changes.push(([step, run], vec![(at, item)])),
        }
    }
    changes
}

fn drawn<'a>(steps: &'a [Step], spaces: &'a [Space], target: [f32; 4]) -> Vec<Drawn<'a>> {
    let mut drawn = Vec::new();
    for (at_step, step) in steps.iter().enumerate() {
        match step {
            Step::Runs(runs) => {
                for (at_run, run) in runs.iter().enumerate() {
                    let Run::Items { space, items } = run else {
                        return drawn;
                    };
                    let space = &spaces[*space as usize];
                    drawn.extend(items.iter().enumerate().map(|(at, item)| Drawn {
                        item: Some(([at_step, at_run, at], space, item)),
                        reach: overlap(scene::reach(space, item), target),
                    }));
                }
            }
            Step::Group { steps, bounds, .. } if !Step::splits(steps) => drawn.push(Drawn {
                item: None,
                reach: overlap(*bounds, target),
            }),
            Step::Group { .. } | Step::Filter { .. } => return drawn,
        }
    }
    drawn
}

/// What of `drawn` lies beneath the punch `item`, which `space` holds and which erases within
/// `area`: nothing, one see-through fill, or none of these.
fn beneath(
    drawn: &[Drawn<'_>],
    space: &Space,
    item: &Item,
    area: [f32; 4],
) -> Option<Option<usize>> {
    let mut fill = None;
    for (looked, (at, before)) in drawn.iter().enumerate().rev().enumerate() {
        if looked == LOOKED_AT {
            return None;
        }
        if !overlaps(before.reach, area) {
            continue;
        }
        let (_, held, under) = before.item?;
        if punch(under).is_some() {
            if holds(held, under, space, item, area) {
                break;
            }
            continue;
        }
        if fill.is_some() || !see_through(held, under) {
            return None;
        }
        fill = Some(at);
    }
    Some(fill)
}

fn punch(item: &Item) -> Option<Hole> {
    match item {
        Item::Punch { rect, radius, .. } => Some(Hole {
            rect: *rect,
            radius: *radius,
        }),
        _ => None,
    }
}

/// Whether the punch `item`, which erases within `area`, erases all of what its shape covers of
/// `beneath`: nothing clips it there.
fn erases_all(space: &Space, item: &Item, area: [f32; 4], beneath: [f32; 4]) -> bool {
    let Item::Punch {
        clip,
        turn: Turn::NONE,
        ..
    } = item
    else {
        return false;
    };
    let clip = overlap(scene::shifted(*clip, space.translation), space.clip);
    scene::erases(space)
        && overlap(beneath, clip) == beneath
        && space.rounds.iter().all(|round| round.holds(area))
}

/// Whether the punch `over` erased all that the later punch `item`, which erases within `area`,
/// does: that is within it, or within a round it is clipped to that is.
fn holds(over: &Space, first: &Item, space: &Space, item: &Item, area: [f32; 4]) -> bool {
    let Some(hole) = punch(first) else {
        return false;
    };
    if !erases_all(over, first, whole(scene::reach(over, first)), area) {
        return false;
    }
    let shape = Rounding {
        rect: scene::shifted(hole.rect, over.translation),
        radii: [hole.radius; 4],
        turn: Turn::NONE,
    };
    let own = match (punch(item), item) {
        (
            Some(own),
            Item::Punch {
                turn: Turn::NONE, ..
            },
        ) => Some(Rounding {
            rect: scene::shifted(own.rect, space.translation),
            radii: [own.radius; 4],
            turn: Turn::NONE,
        }),
        _ => None,
    };
    let mut within = own.iter().chain(space.rounds.iter());
    shape.holds(area)
        || within.any(|round| {
            round.turn == Turn::NONE
                && overlap(round.rect, shape.rect) == round.rect
                && round.radii.iter().all(|radius| *radius >= hole.radius)
        })
}

/// Whether `item` is a fill that something shows through. An opaque one is left whole: what fades
/// into it goes by its being there.
fn see_through(space: &Space, item: &Item) -> bool {
    match item {
        Item::Rect {
            color,
            radii,
            stroke,
            turn: Turn::NONE,
            ..
        } => {
            let faded = space.widths.iter().any(|width| *width > 0.0);
            *radii == [0.0; 4] && *stroke == 0.0 && (color[3] < 255 || space.opacity < 1.0 || faded)
        }
        _ => false,
    }
}

/// The fill `item`, which `space` holds, but for `holes`.
fn around(space: &Space, item: &Item, holes: &[Hole]) -> Option<Item> {
    let Item::Rect {
        rect, clip, color, ..
    } = item
    else {
        return None;
    };
    let [x, y] = space.translation;
    let holes = holes.iter().map(|hole| Hole {
        rect: scene::shifted(hole.rect, [-x, -y]),
        ..*hole
    });
    let [left, top, right, bottom] = holes
        .clone()
        .fold(*rect, |around, hole| joined(around, hole.rect));
    let mut path = beui_vello::rect([left - 1.0, top - 1.0, right + 1.0, bottom + 1.0])
        .to_path(beui_vello::TOLERANCE);
    for hole in holes {
        path.extend(beui_vello::rounded_path(
            beui_vello::rect(hole.rect),
            [hole.radius; 4],
        ));
    }
    Some(Item::Path {
        path: Rc::new(path),
        style: Painted::Fill(Fill::EvenOdd),
        transform: Affine::IDENTITY,
        reach: *rect,
        clip: overlap(*clip, *rect),
        color: *color,
        seamed: false,
    })
}

/// The whole pixels `area` reaches.
pub(crate) fn whole([left, top, right, bottom]: [f32; 4]) -> [f32; 4] {
    [left.floor(), top.floor(), right.ceil(), bottom.ceil()]
}

impl Items {
    /// These, but for those at the places in `changed`, in order, which others take or none does.
    fn with(&self, changed: Vec<(usize, Option<Item>)>) -> Self {
        let mut items = Self::default();
        let mut changed = changed.into_iter().peekable();
        let mut first = 0;
        for piece in &self.0 {
            let count = piece.items().len();
            let mut from = 0;
            while let Some((at, item)) = changed.next_if(|(at, _)| *at < first + count) {
                items.extend(Self(vec![piece.part(from, at - first)]));
                items.extend(Self::of(item.into_iter().collect()));
                from = at - first + 1;
            }
            items.extend(Self(vec![piece.part(from, count)]));
            first += count;
        }
        items
    }
}

impl Piece {
    fn part(&self, from: usize, to: usize) -> Self {
        match self {
            Self::Own(items) => Self::Own(items[from..to].to_vec()),
            Self::Listed { encoded, start, .. } => Self::Listed {
                encoded: Rc::clone(encoded),
                start: start + from,
                count: to - from,
            },
        }
    }
}
