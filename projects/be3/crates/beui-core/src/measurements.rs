//! What layout measured of each node, kept to answer the same ask again without measuring:
//! sizes by the space offered, baselines, min widths and least lengths, each for the pixels per
//! point it was laid out at, which a node taken to another window changes. The document decides
//! when an answer is current (a stale node, a layout revision past the watermark); this only
//! holds them.

use beui_types::NodeId;
use beui_types::Vec2;
use beui_types::layout::Direction;

use crate::node::NodeMap;

/// How many answers each node keeps of each kind: the oldest goes for a new one.
const REMEMBERED: usize = 4;

#[derive(Default)]
pub(crate) struct Measurements {
    sizes: NodeMap<Vec<Scaled<Measurement>>>,
    /// Whether what was measured since `enter_offer` read the space offered.
    offer_dependent: bool,
    baselines: NodeMap<Vec<Scaled<(Vec2, Option<f32>)>>>,
    min_widths: NodeMap<Scaled<f32>>,
    least_lengths: NodeMap<Vec<Scaled<(Direction, f32, f32)>>>,
}

/// `value` as laid out at `scale` pixels per point.
#[derive(Clone, Copy)]
struct Scaled<T> {
    scale: f32,
    value: T,
}

impl<T> Scaled<T> {
    fn at(&self, scale: f32) -> Option<&T> {
        (self.scale == scale).then_some(&self.value)
    }
}

#[derive(Clone, Copy)]
struct Measurement {
    offered: Vec2,
    size: Vec2,
    offer_dependent: bool,
}

fn same_size(left: Vec2, right: Vec2) -> bool {
    left.x.to_bits() == right.x.to_bits() && left.y.to_bits() == right.y.to_bits()
}

fn still_fits(offered: Vec2, size: Vec2, available: Vec2) -> bool {
    axis_still_fits(offered.x, size.x, available.x)
        && axis_still_fits(offered.y, size.y, available.y)
}

fn axis_still_fits(offered: f32, size: f32, available: f32) -> bool {
    if offered.to_bits() == available.to_bits() {
        return true;
    }
    match offered.is_finite() {
        true => available.is_finite() && size <= available && available <= offered,
        false => available.to_bits() == size.to_bits(),
    }
}

/// Keeps `value` for `matches`' key at `scale` in `held`, dropping the one it replaces and, past
/// `REMEMBERED`, the oldest.
fn keep<T>(held: &mut Vec<Scaled<T>>, scale: f32, value: T, matches: impl Fn(&T) -> bool) {
    held.retain(|held| !held.at(scale).is_some_and(&matches));
    if held.len() >= REMEMBERED {
        held.remove(0);
    }
    held.push(Scaled { scale, value });
}

impl Measurements {
    /// Forgets all `id`'s answers.
    pub(crate) fn forget(&mut self, id: NodeId) {
        self.sizes.remove(&id);
        self.baselines.remove(&id);
        self.min_widths.remove(&id);
        self.least_lengths.remove(&id);
    }

    /// The size `id` measured for `available`, or for a space it still fits that it did not
    /// read; an answer that read the space offered makes what measures now depend on it too.
    pub(crate) fn size(&mut self, id: NodeId, scale: f32, available: Vec2) -> Option<Vec2> {
        let held = self.sizes.get(&id)?;
        let at_scale = || held.iter().filter_map(|held| held.at(scale));
        let found = at_scale()
            .find(|held| same_size(held.offered, available))
            .or_else(|| {
                at_scale().find(|held| {
                    !held.offer_dependent && still_fits(held.offered, held.size, available)
                })
            })
            .copied()?;
        self.offer_dependent |= found.offer_dependent;
        Some(found.size)
    }

    pub(crate) fn note_offer_dependent(&mut self) {
        self.offer_dependent = true;
    }

    /// Starts a measurement: whether what measured around it read the space offered.
    pub(crate) fn enter_offer(&mut self) -> bool {
        std::mem::take(&mut self.offer_dependent)
    }

    /// Ends the measurement `enter_offer` started, given what it answered: whether it read
    /// the space offered.
    pub(crate) fn leave_offer(&mut self, outer: bool) -> bool {
        let dependent = self.offer_dependent;
        self.offer_dependent |= outer;
        dependent
    }

    pub(crate) fn keep_size(
        &mut self,
        id: NodeId,
        scale: f32,
        available: Vec2,
        size: Vec2,
        offer_dependent: bool,
    ) {
        let measurement = Measurement {
            offered: available,
            size,
            offer_dependent,
        };
        keep(self.sizes.get_or_default(id), scale, measurement, |held| {
            same_size(held.offered, available)
        });
    }

    pub(crate) fn baseline(&self, id: NodeId, scale: f32, available: Vec2) -> Option<Option<f32>> {
        self.baselines
            .get(&id)?
            .iter()
            .filter_map(|held| held.at(scale))
            .find(|(offered, _)| same_size(*offered, available))
            .map(|(_, baseline)| *baseline)
    }

    pub(crate) fn keep_baseline(
        &mut self,
        id: NodeId,
        scale: f32,
        available: Vec2,
        baseline: Option<f32>,
    ) {
        keep(
            self.baselines.get_or_default(id),
            scale,
            (available, baseline),
            |(offered, _)| same_size(*offered, available),
        );
    }

    pub(crate) fn min_width(&self, id: NodeId, scale: f32) -> Option<f32> {
        self.min_widths.get(&id)?.at(scale).copied()
    }

    pub(crate) fn keep_min_width(&mut self, id: NodeId, scale: f32, width: f32) {
        let value = width;
        self.min_widths.insert(id, Scaled { scale, value });
    }

    pub(crate) fn least_length(
        &self,
        id: NodeId,
        scale: f32,
        direction: Direction,
        cross: f32,
    ) -> Option<f32> {
        self.least_lengths
            .get(&id)?
            .iter()
            .filter_map(|held| held.at(scale))
            .find(|(held, offered, _)| *held == direction && offered.to_bits() == cross.to_bits())
            .map(|(_, _, least)| *least)
    }

    pub(crate) fn keep_least_length(
        &mut self,
        id: NodeId,
        scale: f32,
        direction: Direction,
        cross: f32,
        least: f32,
    ) {
        keep(
            self.least_lengths.get_or_default(id),
            scale,
            (direction, cross, least),
            |(held, offered, _)| *held == direction && offered.to_bits() == cross.to_bits(),
        );
    }
}
