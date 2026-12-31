use std::collections::{BTreeMap, HashMap, HashSet};

use be_block_model::{
    Anchor, BlockRef, Bounds, Change, Document, Edit, Grid, Item, List, Map, Misread, Model, ObjectId, Place, Placed, RichText, Series, marks::Rich,
};
use be_wasm_schema::Schema;
use uuid::Uuid;

use be_block_content::{ChildChange, Root};
use be_type_database::database::{
    CellValue, DatabaseValue, Links, cells_of, relinked, stored, unread_links,
};

use crate::raster::{
    self, CanvasPixel, CanvasPixelUpdate, CanvasRaster, CanvasRasterAnchor,
    MAX_RASTER_PALETTE_COLORS, default_raster_palette, raster_dimensions, valid_dimension,
};

mod reader;

pub use reader::CanvasReader;

pub const BINDING_GAP: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasPoint {
    pub x: f32,
    pub y: f32,
}

impl CanvasPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    fn plus(self, by: Self) -> Self {
        Self::new(self.x + by.x, self.y + by.y)
    }

    fn told(self) -> Self {
        Self::new(told(self.x, 0.0), told(self.y, 0.0))
    }
}

const FARTHEST: f32 = 1.0e9;

/// What a stored number reads as: `unless` where it is none, and never so far that what is worked
/// out of it is none. Whatever reads an entity reads its numbers so (`CanvasEntity::settled`).
fn told(number: f32, unless: f32) -> f32 {
    match number.is_finite() {
        true => number.clamp(-FARTHEST, FARTHEST),
        false => unless,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasTransform {
    pub center: CanvasPoint,
    pub size: CanvasPoint,
    pub rotation: f32,
}

impl CanvasTransform {
    pub const fn new(center: CanvasPoint, size: CanvasPoint, rotation: f32) -> Self {
        Self {
            center,
            size,
            rotation,
        }
    }

    pub fn to_world(self, local: CanvasPoint) -> CanvasPoint {
        let scaled = CanvasPoint::new(local.x * self.size.x, local.y * self.size.y);
        let turned = rotated(scaled, self.rotation);
        CanvasPoint::new(self.center.x + turned.x, self.center.y + turned.y)
    }

    pub fn corners(self) -> [CanvasPoint; 4] {
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
            .map(|(x, y)| self.to_world(CanvasPoint::new(x, y)))
    }

    pub fn to_local(self, world: CanvasPoint) -> CanvasPoint {
        let relative = CanvasPoint::new(world.x - self.center.x, world.y - self.center.y);
        let turned = rotated(relative, -self.rotation);
        CanvasPoint::new(
            turned.x / self.size.x.max(0.001),
            turned.y / self.size.y.max(0.001),
        )
    }
}

fn rotated(point: CanvasPoint, angle: f32) -> CanvasPoint {
    let (sin, cos) = angle.sin_cos();
    CanvasPoint::new(point.x * cos - point.y * sin, point.x * sin + point.y * cos)
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasShape {
    #[default]
    #[schema(default)]
    Rectangle,
    Ellipse,
    Diamond,
    Path,
    Freehand,
    Text,
    Image,
    Block,
    Editor,
    Frame,
    Raster,
    /// Holds things, and is nothing itself: its box is around what it holds.
    Group,
}

impl CanvasShape {
    pub fn embeds_block(self) -> bool {
        matches!(self, Self::Image | Self::Block | Self::Editor)
    }

    pub fn has_points(self) -> bool {
        matches!(self, Self::Path | Self::Freehand)
    }

    /// Whether its box is its own, and not around its points or around what it holds.
    fn has_area(self) -> bool {
        !self.has_points() && self != Self::Group
    }

    pub fn bindable(self) -> bool {
        matches!(
            self,
            Self::Rectangle
                | Self::Ellipse
                | Self::Diamond
                | Self::Text
                | Self::Image
                | Self::Block
                | Self::Editor
        )
    }

    pub fn within(self, local: CanvasPoint) -> CanvasPoint {
        if self.contains_local(local) {
            return local;
        }
        let (mut inside, mut outside) = (0.0, 1.0);
        for _ in 0..24 {
            let middle = (inside + outside) * 0.5;
            match self.contains_local(CanvasPoint::new(local.x * middle, local.y * middle)) {
                true => inside = middle,
                false => outside = middle,
            }
        }
        CanvasPoint::new(local.x * inside, local.y * inside)
    }

    pub fn contains_local(self, local: CanvasPoint) -> bool {
        match self {
            Self::Ellipse => (local.x * 2.0).powi(2) + (local.y * 2.0).powi(2) <= 1.0,
            Self::Diamond => local.x.abs() + local.y.abs() <= 0.5,
            _ => local.x.abs() <= 0.5 && local.y.abs() <= 0.5,
        }
    }
}

/// A point of a path, `id` its own for as long as it is there. Its handles are said from it, so
/// they go where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasPathPoint {
    pub id: Uuid,
    pub x: f32,
    pub y: f32,
    pub handle_in: Option<CanvasPoint>,
    pub handle_out: Option<CanvasPoint>,
}

impl CanvasPathPoint {
    pub fn new(at: CanvasPoint) -> Self {
        Self {
            id: Uuid::new_v4(),
            x: at.x,
            y: at.y,
            handle_in: None,
            handle_out: None,
        }
    }

    pub const fn at(self) -> CanvasPoint {
        CanvasPoint::new(self.x, self.y)
    }

    pub const fn moved_to(self, at: CanvasPoint) -> Self {
        Self {
            x: at.x,
            y: at.y,
            ..self
        }
    }

    /// Where the curve that arrives here comes from: the point itself without a handle.
    pub fn arrives_from(self) -> CanvasPoint {
        self.at().plus(self.handle_in.unwrap_or_default())
    }

    /// Where the curve that leaves here goes toward.
    pub fn leaves_toward(self) -> CanvasPoint {
        self.at().plus(self.handle_out.unwrap_or_default())
    }

    pub fn is_curved_to(self, next: Self) -> bool {
        self.handle_out.is_some() || next.handle_in.is_some()
    }

    /// Itself and the ends of its handles.
    fn reach(self) -> [CanvasPoint; 3] {
        [self.at(), self.arrives_from(), self.leaves_toward()]
    }
}

/// Where a pen was, and how hard it pressed there, from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasSample {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
}

impl CanvasSample {
    pub const fn new(at: CanvasPoint, pressure: f32) -> Self {
        Self {
            x: at.x,
            y: at.y,
            pressure,
        }
    }

    pub const fn at(self) -> CanvasPoint {
        CanvasPoint::new(self.x, self.y)
    }

    const fn moved_to(self, at: CanvasPoint) -> Self {
        Self::new(at, self.pressure)
    }
}

const PEN_STEPS_A_POINT: f32 = 32.0;
const PEN_PRESSURES: f32 = 255.0;

/// How far a pen went since the sample before, the first since where the stroke began, in whole
/// steps, whose size is the stroke's `stretch`: a third of the bytes that its places would take.
/// Only the one who draws a stroke adds to it, at its end, or all of it is replaced: each step is
/// from the one before, so two people who rewrote some in the middle would shift all after them.
/// What takes a part out of a stroke makes new strokes of the rest.
///
/// It never gains a field, as a `Series` can't say what a build does not know. Whatever else a pen
/// tells, such as its tilt or the time, is a series of its own beside `Entity::stroke`, matched by
/// index: an entry it lacks reads as the default and one too many is ignored. With it go the number
/// of steps it was written for and where the last of them led: a build that does not know it may
/// have replaced the stroke since, and where those no longer hold, it is of another and not read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct PenStep {
    pub x: i32,
    pub y: i32,
    /// How much harder it pressed, in 255ths, on purpose no finer: a stroke's width shows none.
    pub pressure: i16,
}

/// The place that some steps lead to.
#[derive(Clone, Copy, Default)]
struct PenPlace {
    x: i64,
    y: i64,
    pressure: i64,
}

impl PenPlace {
    fn of(sample: CanvasSample) -> Self {
        Self {
            x: sample.x.round() as i64,
            y: sample.y.round() as i64,
            pressure: (sample.pressure.clamp(0.0, 1.0) * PEN_PRESSURES).round() as i64,
        }
    }

    fn after(self, step: PenStep) -> Self {
        Self {
            x: self.x.saturating_add(step.x.into()),
            y: self.y.saturating_add(step.y.into()),
            pressure: self.pressure.saturating_add(step.pressure.into()),
        }
    }

    fn sample(self) -> CanvasSample {
        CanvasSample {
            x: self.x as f32,
            y: self.y as f32,
            pressure: (self.pressure as f32 / PEN_PRESSURES).clamp(0.0, 1.0),
        }
    }
}

impl PenStep {
    fn between(from: PenPlace, to: PenPlace) -> Self {
        let by =
            |from: i64, to: i64, least: i64, most: i64| to.saturating_sub(from).clamp(least, most);
        let far = |from, to| by(from, to, i32::MIN.into(), i32::MAX.into()) as i32;
        Self {
            x: far(from.x, to.x),
            y: far(from.y, to.y),
            pressure: by(from.pressure, to.pressure, i16::MIN.into(), i16::MAX.into()) as i16,
        }
    }

    /// The steps through `samples`, which are in steps, on from what `held` lead to.
    fn through(held: &[Self], samples: &[CanvasSample]) -> Vec<Self> {
        let last = (held.iter()).fold(PenPlace::default(), |at, step| at.after(*step));
        (samples.iter())
            .scan(last, |at, sample| {
                let step = Self::between(*at, PenPlace::of(*sample));
                *at = at.after(step);
                Some(step)
            })
            .collect()
    }

    /// Where `steps` lead, in steps from where the stroke began.
    fn samples(steps: &[Self]) -> Vec<CanvasSample> {
        (steps.iter())
            .scan(PenPlace::default(), |at, step| {
                *at = at.after(*step);
                Some(at.sample())
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasBinding {
    pub entity: Uuid,
    pub anchor: CanvasPoint,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasArrowhead {
    #[default]
    #[schema(default)]
    None,
    Arrow,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasTextWeight {
    #[default]
    #[schema(default)]
    Regular,
    Bold,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasTextAlign {
    #[default]
    #[schema(default)]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasTextVerticalAlign {
    #[default]
    #[schema(default)]
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasTextSize {
    Small,
    #[default]
    #[schema(default)]
    Medium,
    Large,
    ExtraLarge,
    Custom(f32),
}

impl CanvasTextSize {
    pub const TOKENS: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::ExtraLarge];

    pub fn px(self) -> f32 {
        match self {
            Self::Small => 16.0,
            Self::Medium => 20.0,
            Self::Large => 28.0,
            Self::ExtraLarge => 36.0,
            Self::Custom(px) => match px.is_finite() {
                true => px.clamp(4.0, 256.0),
                false => 20.0,
            },
        }
    }

    pub fn scaled(self, factor: f32) -> Self {
        Self::Custom((self.px() * factor).max(4.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasTextStyle {
    pub weight: CanvasTextWeight,
    pub alignment: CanvasTextAlign,
    pub vertical_alignment: CanvasTextVerticalAlign,
    pub line_height: f32,
    pub wrap: bool,
}

impl Default for CanvasTextStyle {
    fn default() -> Self {
        Self {
            weight: CanvasTextWeight::Regular,
            alignment: CanvasTextAlign::Left,
            vertical_alignment: CanvasTextVerticalAlign::Top,
            line_height: 1.2,
            wrap: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasProfile {
    #[default]
    #[schema(default)]
    Prototyping,
    Vector,
    Raster,
}

impl CanvasProfile {
    pub const ALL: [Self; 3] = [Self::Prototyping, Self::Vector, Self::Raster];

    pub fn name(self) -> &'static str {
        match self {
            Self::Prototyping => "Prototyping",
            Self::Vector => "Vector",
            Self::Raster => "Raster",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasHue {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Violet,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasTone {
    Strong,
    Soft,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasColor {
    #[default]
    #[schema(default)]
    Auto,
    Palette {
        hue: CanvasHue,
        tone: CanvasTone,
    },
    Rgba {
        red: u8,
        green: u8,
        blue: u8,
        alpha: u8,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasFill {
    #[default]
    #[schema(default)]
    None,
    Hatched,
    Solid,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasStrokeStyle {
    #[default]
    #[schema(default)]
    Solid,
    Dashed,
    Dotted,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasLook {
    #[default]
    #[schema(default)]
    Clean,
    HandDrawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasStyle {
    pub stroke_color: CanvasColor,
    pub fill_color: CanvasColor,
    pub fill: CanvasFill,
    pub stroke_width: f32,
    pub stroke_style: CanvasStrokeStyle,
    pub look: CanvasLook,
    pub roughness: f32,
    pub opacity: f32,
    pub text_size: CanvasTextSize,
    pub corner_radius: f32,
    pub start_arrowhead: CanvasArrowhead,
    pub end_arrowhead: CanvasArrowhead,
    pub seed: u32,
}

impl Default for CanvasStyle {
    fn default() -> Self {
        Self {
            stroke_color: CanvasColor::Auto,
            fill_color: CanvasColor::Auto,
            fill: CanvasFill::None,
            stroke_width: 2.0,
            stroke_style: CanvasStrokeStyle::Solid,
            look: CanvasLook::Clean,
            roughness: 1.0,
            opacity: 1.0,
            text_size: CanvasTextSize::Medium,
            corner_radius: 0.0,
            start_arrowhead: CanvasArrowhead::None,
            end_arrowhead: CanvasArrowhead::None,
            seed: 0,
        }
    }
}

impl CanvasStyle {
    pub fn filled(&self) -> Option<CanvasColor> {
        (self.fill != CanvasFill::None).then_some(self.fill_color)
    }
}

/// A box in a thing's own space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasArea {
    pub min: CanvasPoint,
    pub size: CanvasPoint,
}

impl CanvasArea {
    pub fn centered(center: CanvasPoint, size: CanvasPoint) -> Self {
        Self {
            min: CanvasPoint::new(center.x - size.x * 0.5, center.y - size.y * 0.5),
            size,
        }
    }

    /// The smallest around all of `points`, at least one unit wide and high, or none at all
    /// without a point.
    fn around(points: impl IntoIterator<Item = CanvasPoint>) -> Self {
        let mut points = points.into_iter();
        let Some(first) = points.next() else {
            return Self::default();
        };
        let (mut low, mut high) = (first, first);
        for at in points {
            low = CanvasPoint::new(low.x.min(at.x), low.y.min(at.y));
            high = CanvasPoint::new(high.x.max(at.x), high.y.max(at.y));
        }
        Self::centered(
            CanvasPoint::new((low.x + high.x) * 0.5, (low.y + high.y) * 0.5),
            CanvasPoint::new((high.x - low.x).max(1.0), (high.y - low.y).max(1.0)),
        )
    }

    fn center(self) -> CanvasPoint {
        CanvasPoint::new(
            self.min.x + self.size.x * 0.5,
            self.min.y + self.size.y * 0.5,
        )
    }
}

/// Where the points a thing is made of lie in its own space: a resize writes this alone, and leaves
/// the points as they were drawn.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub struct CanvasStretch {
    #[schema(default = CanvasPoint::new(1.0, 1.0))]
    by: CanvasPoint,
    /// Where the point at 0, 0 goes.
    to: CanvasPoint,
}

impl Default for CanvasStretch {
    fn default() -> Self {
        Self {
            by: CanvasPoint::new(1.0, 1.0),
            to: CanvasPoint::default(),
        }
    }
}

impl CanvasStretch {
    fn told(self) -> Self {
        let by = |by: f32| match by.is_finite() && by != 0.0 {
            true => by.abs().clamp(1.0e-6, 1.0e6).copysign(by),
            false => 1.0,
        };
        Self {
            by: CanvasPoint::new(by(self.by.x), by(self.by.y)),
            to: self.to.told(),
        }
    }

    fn along(self, by: CanvasPoint) -> CanvasPoint {
        CanvasPoint::new(by.x * self.by.x, by.y * self.by.y)
    }

    fn outside(self, at: CanvasPoint) -> CanvasPoint {
        self.along(at).plus(self.to)
    }

    fn inside(self, at: CanvasPoint) -> CanvasPoint {
        CanvasPoint::new(
            (at.x - self.to.x) / self.by.x,
            (at.y - self.to.y) / self.by.y,
        )
    }

    /// The one that puts into `new` what this one puts into `old`, less what `flat` says the points
    /// have no size along, x and y, which has no other: a box is no thinner than one.
    fn carried(self, old: CanvasArea, new: CanvasArea, flat: [bool; 2]) -> Self {
        let by = |flat: bool, old: f32, new: f32| match flat {
            true => 1.0,
            false => new / old.max(0.001),
        };
        let by = CanvasPoint::new(
            by(flat[0], old.size.x, new.size.x),
            by(flat[1], old.size.y, new.size.y),
        );
        let (from, to) = (old.center(), new.center());
        Self {
            by: CanvasPoint::new(self.by.x * by.x, self.by.y * by.y),
            to: CanvasPoint::new(
                to.x + (self.to.x - from.x) * by.x,
                to.y + (self.to.y - from.y) * by.y,
            ),
        }
        .told()
    }
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasComponent {
    pub schema_id: Uuid,
    pub values: BTreeMap<Uuid, CellValue>,
    /// The fields whose value this build does not read all of, and why (`Map::misread`).
    pub unread: BTreeMap<Uuid, Misread>,
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasEntity {
    pub id: Uuid,
    /// Where its own space lies in that of what holds it, which is what is written of its place:
    /// `transform` and `set_transform` say it as a box on the canvas.
    position: CanvasPoint,
    rotation: f32,
    /// What holds it, and what comes of that.
    within: CanvasWithin,
    /// Its box in its own space. One made of points has the box around them, and a group around
    /// what it holds.
    area: CanvasArea,
    pub shape: CanvasShape,
    pub block: Option<Uuid>,
    pub scale: f32,
    /// A path's points.
    path: Vec<CanvasPathPoint>,
    /// What a pen went through.
    stroke: Vec<CanvasSample>,
    /// Where those of either lie in its own space.
    stretch: CanvasStretch,
    pub bindings: [Option<CanvasBinding>; 2],
    #[schema(with = Rich)]
    pub text: RichText,
    pub placeholder: String,
    pub text_style: CanvasTextStyle,
    pub style: CanvasStyle,
    /// Whether it was hidden itself (`is_hidden`).
    pub hidden: bool,
    /// Whether it was locked itself (`is_locked`).
    pub locked: bool,
    /// Why this build does not read all the entity is, if it does not: a newer version's takes no
    /// change here but to be removed. One whose shape is not read is a dashed box that says so.
    pub misread: Option<Misread>,
    pub components: Vec<CanvasComponent>,
}

/// A space in another: where its middle lies there, and how far it is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct CanvasSpace {
    position: CanvasPoint,
    rotation: f32,
}

impl CanvasSpace {
    /// `at` of this space, in the other.
    fn outside(self, at: CanvasPoint) -> CanvasPoint {
        let turned = rotated(at, self.rotation);
        CanvasPoint::new(self.position.x + turned.x, self.position.y + turned.y)
    }

    /// `at` of the other space, in this one.
    fn inside(self, at: CanvasPoint) -> CanvasPoint {
        let from = CanvasPoint::new(at.x - self.position.x, at.y - self.position.y);
        rotated(from, -self.rotation)
    }

    /// `space`, which lies in this one, as it lies in the other.
    fn holding(self, space: Self) -> Self {
        Self {
            position: self.outside(space.position),
            rotation: self.rotation + space.rotation,
        }
    }
}

/// What holds a thing, None for the canvas itself, and what a thing is by being held there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasWithin {
    holder: Option<Uuid>,
    /// The holder's space on the canvas.
    space: CanvasSpace,
    hidden: bool,
    locked: bool,
}

impl CanvasWithin {
    /// Where the holder's own place is.
    pub fn origin(&self) -> CanvasPoint {
        self.space.position
    }

    /// The same of a holder that is at no distance: what it holds is told from the holder's place,
    /// so that moving the holder changes none of it.
    pub fn from_origin(self) -> Self {
        let space = CanvasSpace {
            position: CanvasPoint::default(),
            ..self.space
        };
        Self { space, ..self }
    }

    /// What a holder held so makes of what it holds: `alone` is what it would on the canvas itself.
    pub fn holding(self, alone: Self) -> Self {
        Self {
            holder: alone.holder,
            space: self.space.holding(alone.space),
            hidden: self.hidden || alone.hidden,
            locked: self.locked || alone.locked,
        }
    }
}

impl CanvasEntity {
    /// Whether it takes no change here: the person locked it or what holds it, or only a newer
    /// build reads all of it.
    pub fn is_locked(&self) -> bool {
        self.locked || self.is_newer() || self.within.locked
    }

    /// Whether it is hidden, itself or with what holds it.
    pub fn is_hidden(&self) -> bool {
        self.hidden || self.within.hidden
    }

    /// Whether deleting takes it: one a person locked, itself or with what holds it, does not go,
    /// and one this build does not read all of does.
    pub fn is_removable(&self) -> bool {
        !self.locked && !self.within.locked
    }

    /// The entity that holds it, None for the canvas itself.
    pub fn holder(&self) -> Option<Uuid> {
        self.within.holder
    }

    /// The same where it shows, held by the canvas itself.
    pub fn let_out(&mut self) {
        self.put_within(CanvasWithin::default());
    }

    /// The same as it shows with its holder moved by `by`: to read, not to write.
    pub fn carried(mut self, by: CanvasPoint) -> Self {
        let at = self.within.space.position;
        self.within.space.position = CanvasPoint::new(at.x + by.x, at.y + by.y);
        self
    }

    /// Says that what holds it is named `holder`: a copy's is a copy.
    pub fn name_holder(&mut self, holder: Uuid) {
        self.within.holder = Some(holder);
    }

    /// What it makes of what it holds.
    pub fn holds(&self) -> CanvasWithin {
        CanvasWithin {
            holder: Some(self.id),
            space: self.space(),
            hidden: self.is_hidden(),
            locked: self.is_locked(),
        }
    }

    /// Its own space on the canvas.
    fn space(&self) -> CanvasSpace {
        self.within.space.holding(CanvasSpace {
            position: self.position,
            rotation: self.rotation,
        })
    }

    pub fn is_newer(&self) -> bool {
        self.misread == Some(Misread::Newer)
    }

    /// Whether it holds what this build does not read, itself or in a component's value, which a
    /// copy of it made here would lack.
    pub fn copies_short(&self) -> bool {
        let short = |component: &CanvasComponent| !component.unread.is_empty();
        self.misread.is_some() || self.components.iter().any(short)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CanvasLayerMove {
    BringToFront,
    ForwardOne,
    BackOne,
    SendToBack,
}

#[derive(Clone, Debug, PartialEq)]
pub enum InfiniteCanvasOperation {
    Add {
        entity: Box<CanvasEntity>,
        pixels: Option<CanvasRaster>,
    },
    Update {
        entities: Vec<CanvasEntity>,
    },
    Remove {
        ids: Vec<Uuid>,
    },
    /// Moves each of `ids` among what is held with it.
    Reorder {
        ids: Vec<Uuid>,
        movement: CanvasLayerMove,
    },
    /// Puts `ids`, in this order, into `holder`, or onto the canvas itself, right below `below`
    /// or on top of what is there. They stay where they show.
    Place {
        ids: Vec<Uuid>,
        holder: Option<Uuid>,
        below: Option<Uuid>,
    },
    /// Puts `ids`, in this order, into a new group named `id`, where the last of them is.
    Group {
        id: Uuid,
        ids: Vec<Uuid>,
    },
    /// Puts what each of `ids` holds where that itself is. A group is gone then.
    Ungroup {
        ids: Vec<Uuid>,
    },
    /// Has the pen go on through `samples` of the canvas.
    Extend {
        id: Uuid,
        samples: Vec<CanvasSample>,
    },
    Paint {
        id: Uuid,
        pixels: Vec<CanvasPixelUpdate>,
    },
    Fill {
        id: Uuid,
        x: u16,
        y: u16,
        color: CanvasPixel,
    },
    ReplaceColor {
        id: Uuid,
        from: CanvasPixel,
        to: CanvasPixel,
    },
    Clear {
        id: Uuid,
    },
    Resize {
        id: Uuid,
        width: u16,
        height: u16,
        anchor: CanvasRasterAnchor,
    },
    AddColor {
        color: CanvasPixel,
    },
    /// Takes `color` out of the raster palette, but for its last.
    RemoveColor {
        color: CanvasPixel,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CanvasGridSpacing {
    Small,
    #[default]
    #[schema(default)]
    Medium,
    Large,
}

impl CanvasGridSpacing {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn name(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub struct CanvasGrid {
    pub hidden: bool,
    pub spacing: CanvasGridSpacing,
}

impl CanvasGrid {
    pub fn shown(self) -> Option<CanvasGridSpacing> {
        (!self.hidden).then_some(self.spacing)
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Canvas {
    pub entities: List<Entity>,
    pub grid: CanvasGrid,
    pub profile: CanvasProfile,
    /// The raster palette, empty for the usual one (`default_raster_palette`).
    pub palette: List<Swatch>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Swatch {
    pub color: CanvasPixel,
}

impl Swatch {
    /// Two people who add a colour at once both give it this id, so that it is there once.
    fn id(color: CanvasPixel) -> ObjectId {
        const SWATCH: u128 = 0x7bd5_19c2_4e60_4d3f_9a81_c36e_0000_0000;
        ObjectId::from_uuid(Uuid::from_u128(
            SWATCH | u128::from(u32::from_be_bytes(color.rgba())),
        ))
    }

    fn insert(color: CanvasPixel) -> Change {
        let id = Self::id(color);
        Canvas::PALETTE.insert_as(id, ObjectId::ROOT, Anchor::End, &Self { color })
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Entity {
    pub shape: Option<CanvasShape>,
    /// Where the thing's own space lies in that of what holds it, and how it is turned there, in
    /// radians. All else of the thing is in its own space, and means the same whatever holds it.
    pub position: Placed<CanvasPoint>,
    pub rotation: Placed<f32>,
    /// Its box. One made of points or of what it holds has none, but a box around those, and so has
    /// one of a kind this build does not know: a kind added later says its box here, or is made of
    /// `path`, `stroke` and `children`.
    pub area: CanvasArea,
    pub block: Option<BlockRef>,
    pub scale: f32,
    pub path: List<PathPoint>,
    pub stroke: Series<PenStep>,
    /// Where the points of `path` and `stroke` lie in its own space.
    pub stretch: CanvasStretch,
    pub start_binding: Option<CanvasBinding>,
    pub end_binding: Option<CanvasBinding>,
    pub text: RichText,
    pub placeholder: String,
    pub text_weight: CanvasTextWeight,
    pub text_align: CanvasTextAlign,
    pub text_vertical_align: CanvasTextVerticalAlign,
    pub line_height: f32,
    pub wrap: bool,
    pub stroke_color: CanvasColor,
    pub fill_color: CanvasColor,
    pub fill: CanvasFill,
    pub stroke_width: f32,
    pub stroke_style: CanvasStrokeStyle,
    pub look: CanvasLook,
    pub roughness: f32,
    pub opacity: f32,
    pub text_size: CanvasTextSize,
    pub corner_radius: f32,
    pub start_arrowhead: CanvasArrowhead,
    pub end_arrowhead: CanvasArrowhead,
    pub seed: u32,
    pub hidden: bool,
    pub locked: bool,
    pub components: List<Component>,
    pub pixels: Grid<[u8; 4]>,
    /// What it holds, in the order that is drawn in, over the thing itself.
    pub children: List<Entity>,
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

/// A point of a path, and its handles from it.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct PathPoint {
    pub at: CanvasPoint,
    pub handle_in: Option<CanvasPoint>,
    pub handle_out: Option<CanvasPoint>,
}

impl PathPoint {
    fn of(point: CanvasPathPoint) -> Self {
        Self {
            at: point.at(),
            handle_in: point.handle_in,
            handle_out: point.handle_out,
        }
    }

    fn view(&self, id: ObjectId) -> CanvasPathPoint {
        CanvasPathPoint {
            id: id.as_uuid(),
            x: self.at.x,
            y: self.at.y,
            handle_in: self.handle_in,
            handle_out: self.handle_out,
        }
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Component {
    pub schema: Option<BlockRef>,
    pub values: Map<Uuid, DatabaseValue>,
    pub links: Links,
    #[schema(unknown)]
    pub misread: Option<Misread>,
}

impl Entity {
    fn of(entity: &CanvasEntity) -> Self {
        let (style, text) = (entity.style, entity.text_style);
        Self {
            shape: Some(entity.shape),
            position: Placed(entity.position),
            rotation: Placed(entity.rotation),
            area: match entity.shape.has_area() {
                true => entity.area,
                false => CanvasArea::default(),
            },
            block: entity.block.map(BlockRef),
            scale: entity.scale,
            path: List::with_ids(
                (entity.path.iter())
                    .map(|point| (ObjectId::from_uuid(point.id), PathPoint::of(*point))),
            ),
            stroke: PenStep::through(&[], &entity.stroke).into(),
            stretch: entity.stretch,
            start_binding: entity.bindings[0],
            end_binding: entity.bindings[1],
            text: entity.text.clone(),
            placeholder: entity.placeholder.clone(),
            text_weight: text.weight,
            text_align: text.alignment,
            text_vertical_align: text.vertical_alignment,
            line_height: text.line_height,
            wrap: text.wrap,
            stroke_color: style.stroke_color,
            fill_color: style.fill_color,
            fill: style.fill,
            stroke_width: style.stroke_width,
            stroke_style: style.stroke_style,
            look: style.look,
            roughness: style.roughness,
            opacity: style.opacity,
            text_size: style.text_size,
            corner_radius: style.corner_radius,
            start_arrowhead: style.start_arrowhead,
            end_arrowhead: style.end_arrowhead,
            seed: style.seed,
            hidden: entity.hidden,
            locked: entity.locked,
            components: entity.components.iter().map(Component::of).collect(),
            pixels: Grid::default(),
            children: List::default(),
            misread: None,
        }
    }

    fn with_pixels(mut entity: CanvasEntity, pixels: Option<&CanvasRaster>) -> Self {
        if entity.shape != CanvasShape::Raster {
            return Self::of(&entity);
        }
        let CanvasTransform { center, size, .. } = entity.transform();
        let given = size.x.is_finite() && size.y.is_finite() && size.x != 0.0 && size.y != 0.0;
        let (width, height) = match pixels {
            Some(raster) => (raster.width(), raster.height()),
            None => raster_dimensions(size),
        };
        if pixels.is_none() || !given {
            entity.set_transform(CanvasTransform::raster(center, width, height));
        }
        Self {
            pixels: match pixels {
                Some(raster) => raster.grid().clone(),
                None => Grid::new(Bounds::new(0, 0, u32::from(width), u32::from(height))),
            },
            ..Self::of(&entity)
        }
    }

    pub fn raster(&self) -> Option<CanvasRaster> {
        match self.shape {
            Some(CanvasShape::Raster) => CanvasRaster::of(&self.pixels),
            _ => None,
        }
    }

    /// It as the entity `id`, held as `within` says, its ends where they were left
    /// (`CanvasEntity::follow`), and its box `around` what it holds if that is what tells it
    /// (`CanvasReader::around_unread`). A group has none here (`CanvasReader::entity`).
    pub fn view_in(
        &self,
        id: ObjectId,
        within: CanvasWithin,
        around: Option<CanvasArea>,
    ) -> Option<CanvasEntity> {
        let view = self.view(id)?;
        let area = around.unwrap_or(view.area);
        Some(CanvasEntity {
            within,
            area,
            ..view
        })
    }

    /// It as it is of itself, whatever holds it.
    fn view(&self, id: ObjectId) -> Option<CanvasEntity> {
        // One with a component not all read is itself so, as an entity is written with those it has.
        let components = self.components.iter().map(|component| component.misread);
        let misread = components.chain([self.misread]).max().flatten();
        let path = (self.path.iter()).map(|point| point.view(point.id));
        let Some(shape) = self.shape else {
            let made = CanvasEntity {
                path: path.collect(),
                stroke: PenStep::samples(&self.stroke),
                stretch: self.stretch,
                ..CanvasEntity::blank(id.as_uuid(), CanvasShape::Path)
            }
            .settled();
            return misread.map(|held| {
                CanvasEntity {
                    position: self.position.0,
                    rotation: self.rotation.0,
                    area: match self.area == CanvasArea::default() {
                        true => CanvasArea::around(made.reach()),
                        false => self.area,
                    },
                    placeholder: be_block_content::unread(held).to_owned(),
                    style: CanvasStyle {
                        stroke_style: CanvasStrokeStyle::Dashed,
                        ..CanvasStyle::default()
                    },
                    hidden: self.hidden,
                    locked: self.locked,
                    misread,
                    ..CanvasEntity::blank(id.as_uuid(), CanvasShape::Rectangle)
                }
                .settled()
            });
        };
        let entity = CanvasEntity {
            id: id.as_uuid(),
            position: self.position.0,
            rotation: self.rotation.0,
            within: CanvasWithin::default(),
            area: self.area,
            shape,
            block: self.block.map(|block| block.0),
            scale: self.scale,
            path: path.collect(),
            stroke: PenStep::samples(&self.stroke),
            stretch: self.stretch,
            bindings: [self.start_binding, self.end_binding],
            text: self.text.clone(),
            placeholder: self.placeholder.clone(),
            text_style: CanvasTextStyle {
                weight: self.text_weight,
                alignment: self.text_align,
                vertical_alignment: self.text_vertical_align,
                line_height: self.line_height,
                wrap: self.wrap,
            },
            style: CanvasStyle {
                stroke_color: self.stroke_color,
                fill_color: self.fill_color,
                fill: self.fill,
                stroke_width: self.stroke_width,
                stroke_style: self.stroke_style,
                look: self.look,
                roughness: self.roughness,
                opacity: self.opacity,
                text_size: self.text_size,
                corner_radius: self.corner_radius,
                start_arrowhead: self.start_arrowhead,
                end_arrowhead: self.end_arrowhead,
                seed: self.seed,
            },
            hidden: self.hidden,
            locked: self.locked,
            misread,
            components: self
                .components
                .iter()
                .filter_map(|component| component.view())
                .collect(),
        };
        Some(entity.settled())
    }
}

impl Component {
    fn of(component: &CanvasComponent) -> Self {
        let (values, links) = stored(component.values.clone());
        Self {
            schema: Some(BlockRef(component.schema_id)),
            values,
            links,
            misread: None,
        }
    }

    /// A link that holds more than this build reads counts, as a `CellValue` has only its row.
    fn unread(&self) -> BTreeMap<Uuid, Misread> {
        let links = self.links.iter().filter(|(_, held)| !held.rest.is_empty());
        let links = links.map(|(link, _)| (link.field, Misread::Newer));
        let values = self.values.unread();
        let mut unread = BTreeMap::new();
        for (field, misread) in values
            .map(|(field, misread)| (*field, misread))
            .chain(unread_links(&self.links))
            .chain(links)
        {
            let held = unread.entry(field).or_insert(misread);
            *held = misread.max(*held);
        }
        unread
    }

    /// The id of the one of `schema` put into `entity`, which two people who add it at once both
    /// give it, so that it is there once.
    fn id(entity: ObjectId, schema: Uuid) -> ObjectId {
        ObjectId::from_uuid(Uuid::from_u128(
            entity.as_uuid().as_u128() ^ schema.as_u128(),
        ))
    }

    fn view(&self) -> Option<CanvasComponent> {
        Some(CanvasComponent {
            schema_id: self.schema?.0,
            values: cells_of(&self.values, &self.links),
            unread: self.unread(),
        })
    }
}

impl Canvas {
    pub fn set_grid(grid: CanvasGrid) -> Edit {
        Self::GRID.set(ObjectId::ROOT, &grid).into()
    }

    pub fn palette_in(content: &CanvasContent) -> Vec<CanvasPixel> {
        let swatches = content.ids(ObjectId::ROOT, Self::PALETTE).into_iter();
        let colors: Vec<_> = swatches
            .map(|swatch| content.field(swatch, Swatch::COLOR))
            .collect();
        match colors.is_empty() {
            true => default_raster_palette(),
            false => colors,
        }
    }

    /// Writes the usual palette, of which one is to be changed, where that is what shows.
    fn write_palette(content: &CanvasContent) -> Vec<Change> {
        match content.count(ObjectId::ROOT, Self::PALETTE) {
            0 => (default_raster_palette().into_iter())
                .map(Swatch::insert)
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn raster(content: &CanvasContent, id: Uuid) -> Option<CanvasRaster> {
        let object = ObjectId::from_uuid(id);
        if !content.tree().contains(object)
            || content.field(object, Entity::SHAPE) != Some(CanvasShape::Raster)
        {
            return None;
        }
        CanvasRaster::of(&content.field(object, Entity::PIXELS))
    }

    pub fn with_entities(entities: impl IntoIterator<Item = CanvasEntity>) -> Self {
        let mut seen = HashSet::new();
        let entities: Vec<CanvasEntity> = (entities.into_iter())
            .filter(|entity| !entity.id.is_nil() && seen.insert(entity.id))
            .collect();
        let mut held: HashMap<Option<Uuid>, Vec<CanvasEntity>> = HashMap::new();
        for mut entity in entities {
            if entity
                .holder()
                .is_some_and(|holder| !seen.contains(&holder))
            {
                entity.let_out();
            }
            held.entry(entity.holder()).or_default().push(entity);
        }
        fn list(
            held: &mut HashMap<Option<Uuid>, Vec<CanvasEntity>>,
            holder: Option<Uuid>,
        ) -> List<Entity> {
            let entities = held.remove(&holder).unwrap_or_default();
            List::with_ids(entities.into_iter().map(|entity| {
                let children = list(held, Some(entity.id));
                let id = ObjectId::from_uuid(entity.id);
                let entity = Entity::with_pixels(normalized_entity(entity), None);
                (id, Entity { children, ..entity })
            }))
        }
        Self {
            entities: list(&mut held, None),
            ..Self::default()
        }
    }

    pub fn set_profile(content: &CanvasContent, profile: CanvasProfile) -> Edit {
        match content.field(ObjectId::ROOT, Self::PROFILE) == profile {
            true => Edit::default(),
            false => Self::PROFILE.set(ObjectId::ROOT, &profile).into(),
        }
    }

    /// Every entity as it shows, in the order they are drawn: what one holds follows it.
    pub fn entities(content: &CanvasContent) -> Vec<CanvasEntity> {
        let reader = CanvasReader::new(content);
        (Self::ids(content).into_iter())
            .filter_map(|id| reader.shown(id))
            .collect()
    }

    /// The name of every entity, in the order they are drawn: what one holds follows it.
    pub fn ids(content: &CanvasContent) -> Vec<Uuid> {
        let nested = Self::nested(content);
        nested.into_iter().map(|(id, _)| id).collect()
    }

    /// The same, each with how many others hold it.
    pub fn nested(content: &CanvasContent) -> Vec<(Uuid, usize)> {
        let mut nested = Vec::new();
        for id in Self::held_by(content, None) {
            Self::add(content, id, 0, &mut nested);
        }
        nested
    }

    /// The names of `entity` and of all it holds, at any depth, in the order they are drawn.
    pub fn with_held(content: &CanvasContent, entity: Uuid) -> Vec<Uuid> {
        let mut nested = Vec::new();
        Self::add(content, entity, 0, &mut nested);
        nested.into_iter().map(|(id, _)| id).collect()
    }

    /// Adds `entity` and all it holds, or nothing for a group that holds nothing: people who group
    /// the same things at once, or each take one of its last two out, leave one, and the next edit
    /// of what lies beside it removes it (`gone`).
    fn add(content: &CanvasContent, entity: Uuid, depth: usize, nested: &mut Vec<(Uuid, usize)>) {
        let at = nested.len();
        nested.push((entity, depth));
        for id in Self::held_by(content, Some(entity)) {
            Self::add(content, id, depth + 1, nested);
        }
        if nested.len() == at + 1 && Self::is_group(content, entity) {
            nested.pop();
        }
    }

    fn is_group(content: &CanvasContent, id: Uuid) -> bool {
        content.field(ObjectId::from_uuid(id), Entity::SHAPE) == Some(CanvasShape::Group)
    }

    /// What `holder`, or the canvas itself, holds, in the order that is drawn.
    pub fn held_by(content: &CanvasContent, holder: Option<Uuid>) -> Vec<Uuid> {
        let ids = match holder {
            Some(holder) => content.ids(ObjectId::from_uuid(holder), Entity::CHILDREN),
            None => content.ids(ObjectId::ROOT, Self::ENTITIES),
        };
        ids.into_iter().map(ObjectId::as_uuid).collect()
    }

    /// How many things `holder` holds, or the canvas itself.
    pub fn count_in(content: &CanvasContent, holder: Option<Uuid>) -> usize {
        match holder {
            Some(holder) => content.count(ObjectId::from_uuid(holder), Entity::CHILDREN),
            None => content.count(ObjectId::ROOT, Self::ENTITIES),
        }
    }

    /// Which of what `holder` holds, or the canvas itself, `id` is, in the order they are drawn.
    pub fn index_in(content: &CanvasContent, holder: Option<Uuid>, id: Uuid) -> Option<usize> {
        let id = ObjectId::from_uuid(id);
        match holder {
            Some(holder) => content.index_of(ObjectId::from_uuid(holder), Entity::CHILDREN, id),
            None => content.index_of(ObjectId::ROOT, Self::ENTITIES, id),
        }
    }

    /// The one at `index` of what `holder` holds, or the canvas itself, in the order they are drawn.
    pub fn at_in(content: &CanvasContent, holder: Option<Uuid>, index: usize) -> Option<Uuid> {
        let id = match holder {
            Some(holder) => content.id_at(ObjectId::from_uuid(holder), Entity::CHILDREN, index),
            None => content.id_at(ObjectId::ROOT, Self::ENTITIES, index),
        };
        id.map(ObjectId::as_uuid)
    }

    /// `ids` in the order they are drawn, without those the canvas does not hold.
    pub fn in_order(content: &CanvasContent, ids: impl IntoIterator<Item = Uuid>) -> Vec<Uuid> {
        fn place(
            content: &CanvasContent,
            id: Uuid,
            holders: &mut HashMap<Uuid, Vec<usize>>,
        ) -> Option<Vec<usize>> {
            let holder = Canvas::holder_of(content, id)?;
            let object = ObjectId::from_uuid(id);
            let (mut place, index) = match holder {
                None => (
                    Vec::new(),
                    content.index_of(ObjectId::ROOT, Canvas::ENTITIES, object)?,
                ),
                Some(holder) => {
                    if !holders.contains_key(&holder) {
                        let held = place(content, holder, holders)?;
                        holders.insert(holder, held);
                    }
                    let list = ObjectId::from_uuid(holder);
                    let index = content.index_of(list, Entity::CHILDREN, object)?;
                    (holders[&holder].clone(), index)
                }
            };
            place.push(index);
            Some(place)
        }
        let mut holders = HashMap::new();
        let mut places: Vec<(Vec<usize>, Uuid)> = (ids.into_iter())
            .filter_map(|id| Some((place(content, id, &mut holders)?, id)))
            .collect();
        places.sort_unstable();
        places.into_iter().map(|(_, id)| id).collect()
    }

    fn list_in(holder: Option<Uuid>) -> Place {
        match holder {
            Some(holder) => Entity::CHILDREN.of(ObjectId::from_uuid(holder)),
            None => Self::ENTITIES.of(ObjectId::ROOT),
        }
    }

    /// What holds the entity `id`: None if there is no such entity, or it is something else.
    pub fn holder_of(content: &CanvasContent, id: Uuid) -> Option<Option<Uuid>> {
        Self::holder_at(content.tree().object(ObjectId::from_uuid(id))?.parent()?)
    }

    /// What holds the entities of the list at `place`, or None if it is a list of something else.
    fn holder_at(place: Place) -> Option<Option<Uuid>> {
        match place.object {
            ObjectId::ROOT => (place.field == Self::ENTITIES.index()).then_some(None),
            holder => (place.field == Entity::CHILDREN.index()).then(|| Some(holder.as_uuid())),
        }
    }

    /// What the entity `id` is in, the nearest first.
    pub fn holders(content: &CanvasContent, id: Uuid) -> impl Iterator<Item = Uuid> + '_ {
        let up = |id: &Uuid| Self::holder_of(content, *id).flatten();
        std::iter::successors(up(&id), up)
    }

    fn move_to(holder: Option<Uuid>, anchor: Anchor, object: ObjectId) -> Change {
        match holder {
            Some(holder) => Entity::CHILDREN.move_into(ObjectId::from_uuid(holder), anchor, object),
            None => Self::ENTITIES.move_into(ObjectId::ROOT, anchor, object),
        }
    }

    fn insert_in(holder: Option<Uuid>, anchor: Anchor, id: Uuid, entity: &Entity) -> Change {
        let id = ObjectId::from_uuid(id);
        match holder {
            Some(holder) => {
                Entity::CHILDREN.insert_as(id, ObjectId::from_uuid(holder), anchor, entity)
            }
            None => Self::ENTITIES.insert_as(id, ObjectId::ROOT, anchor, entity),
        }
    }

    pub fn edit_in(content: &CanvasContent, operation: &InfiniteCanvasOperation) -> Edit {
        let reader = CanvasReader::new(content);
        match operation {
            InfiniteCanvasOperation::Add { entity, pixels } => {
                if entity.id.is_nil() || content.tree().contains(ObjectId::from_uuid(entity.id)) {
                    return Edit::default();
                }
                let mut made = normalized_entity(entity.as_ref().clone());
                let held = (made.holder())
                    .filter(|holder| content.tree().contains(ObjectId::from_uuid(*holder)));
                let Some(holder) = held else {
                    let made = Entity::with_pixels(made, pixels.as_ref());
                    return Self::insert_in(entity.holder(), Anchor::End, entity.id, &made).into();
                };
                // Onto the canvas where it shows, then into the holder: once someone removed that,
                // only the second is refused.
                let into = (Self::move_to(Some(holder), Anchor::End, ObjectId::from_uuid(made.id)))
                    .placing(Entity::POSITION, &made.position)
                    .placing(Entity::ROTATION, &made.rotation);
                reader.follow_holder(&mut made);
                made.let_out();
                let made = Entity::with_pixels(made, pixels.as_ref());
                Edit(vec![
                    Self::insert_in(None, Anchor::End, entity.id, &made),
                    into,
                ])
            }
            InfiniteCanvasOperation::Update { entities } => entities
                .iter()
                .flat_map(|update| {
                    let mut update = normalized_entity(update.clone());
                    let object = ObjectId::from_uuid(update.id);
                    let Some(stored) = reader.unboxed(update.id) else {
                        return Vec::new();
                    };
                    let Some(value) = content.read_alone::<Entity>(object) else {
                        return Vec::new();
                    };
                    let held = be_block_model::Item { id: object, value };
                    // Someone put it into something else meanwhile: it goes where it was moved to.
                    if update.holder() != stored.holder() {
                        update.put_within(stored.within);
                    }
                    let mut shown = stored.clone();
                    shown.follow(|id| reader.entity(id));
                    if shown.shape == CanvasShape::Raster || update.shape == CanvasShape::Raster {
                        update.shape = shown.shape;
                    }
                    update_entity(content, &held, &stored, &shown, &update)
                })
                .collect(),
            InfiniteCanvasOperation::Remove { ids } => {
                Edit(Self::without(content, Self::removable(content, ids)))
            }
            InfiniteCanvasOperation::Reorder { ids, movement } => {
                let mut holders: Vec<Option<Uuid>> = Vec::new();
                for holder in ids.iter().filter_map(|id| Self::holder_of(content, *id)) {
                    if !holders.contains(&holder) {
                        holders.push(holder);
                    }
                }
                (holders.into_iter())
                    .flat_map(|holder| {
                        let order = Self::held_by(content, holder);
                        Self::reorder_to(holder, &order, &reordered(&order, ids, *movement), ids).0
                    })
                    .collect()
            }
            InfiniteCanvasOperation::Place { ids, holder, below } => {
                let inside = |holder: Uuid| {
                    ids.contains(&holder)
                        || Self::holders(content, holder).any(|holder| ids.contains(&holder))
                };
                if holder.is_some_and(inside) || Self::too_deep(content, operation) {
                    return Edit::default();
                }
                let anchor = Self::right_below(content, *holder, *below, ids);
                let mut changes = reader.moved(ids, *holder, anchor, reader.within(*holder));
                changes.extend(Self::emptied(content, ids, holder.as_slice()));
                Edit(changes)
            }
            InfiniteCanvasOperation::Group { id, ids } => {
                match Self::too_deep(content, operation) {
                    true => Edit::default(),
                    false => reader.grouped(*id, ids),
                }
            }
            InfiniteCanvasOperation::Ungroup { ids } => {
                let (mut changes, mut moved, mut into) = (Vec::new(), Vec::new(), Vec::new());
                for id in ids {
                    let Some(holder) = Self::holder_of(content, *id) else {
                        continue;
                    };
                    let held = Self::held_by(content, Some(*id));
                    let above = Anchor::After(ObjectId::from_uuid(*id));
                    changes.extend(reader.moved(&held, holder, above, reader.within(holder)));
                    moved.extend(held);
                    into.extend(holder);
                }
                changes.extend(Self::emptied(content, &moved, &into));
                Edit(changes)
            }
            InfiniteCanvasOperation::Extend { id, samples } => {
                Self::extend(content, ObjectId::from_uuid(*id), samples)
            }
            InfiniteCanvasOperation::Paint { id, pixels } => {
                Self::repaint(content, *id, |raster| raster::painted(raster, pixels))
            }
            InfiniteCanvasOperation::Fill { id, x, y, color } => {
                Self::repaint(content, *id, |raster| {
                    raster::filled(raster, *x, *y, *color)
                })
            }
            InfiniteCanvasOperation::ReplaceColor { id, from, to } => {
                Self::repaint(content, *id, |raster| match from == to {
                    true => Vec::new(),
                    false => raster::recolored(raster, |held| (held == *from).then_some(*to)),
                })
            }
            InfiniteCanvasOperation::Clear { id } => Self::repaint(content, *id, |raster| {
                raster::recolored(raster, |held| {
                    (held != CanvasPixel::TRANSPARENT).then_some(CanvasPixel::TRANSPARENT)
                })
            }),
            InfiniteCanvasOperation::Resize {
                id,
                width,
                height,
                anchor,
            } => Self::resize(content, *id, *width, *height, *anchor),
            InfiniteCanvasOperation::AddColor { color } => {
                let held = Self::palette_in(content);
                if held.contains(color) || held.len() >= MAX_RASTER_PALETTE_COLORS {
                    return Edit::default();
                }
                let mut changes = Self::write_palette(content);
                changes.push(Swatch::insert(*color));
                Edit(changes)
            }
            InfiniteCanvasOperation::RemoveColor { color } => {
                let held = Self::palette_in(content);
                if !held.contains(color) || held.len() == 1 {
                    return Edit::default();
                }
                let mut changes = Self::write_palette(content);
                changes.push(Change::remove(Swatch::id(*color)));
                Edit(changes)
            }
        }
    }

    /// Whether a document nests as deep as `entities`, not in it yet, each before what it holds,
    /// would be in `holder`.
    pub fn nests(content: &CanvasContent, holder: Uuid, entities: &[CanvasEntity]) -> bool {
        let mut levels: HashMap<Uuid, usize> = HashMap::new();
        entities.iter().all(|entity| {
            let around = entity.holder().and_then(|holder| levels.get(&holder));
            let level = around.map_or(1, |around| around + 1);
            levels.insert(entity.id, level);
            let deepest = level + usize::from(!entity.path.is_empty());
            content.nests(
                ObjectId::from_uuid(entity.id),
                ObjectId::from_uuid(holder),
                deepest,
            )
        })
    }

    /// Whether `operation` would nest things deeper than a document does, so it does nothing.
    pub fn too_deep(content: &CanvasContent, operation: &InfiniteCanvasOperation) -> bool {
        let (ids, holder, levels) = match operation {
            InfiniteCanvasOperation::Place { ids, holder, .. } => (ids, *holder, 1),
            // The group and what is in it.
            InfiniteCanvasOperation::Group { ids, .. } => {
                let top = ids.last().and_then(|top| Self::holder_of(content, *top));
                (ids, top.flatten(), 2)
            }
            _ => return false,
        };
        let holder = holder.map_or(ObjectId::ROOT, ObjectId::from_uuid);
        let fits = |id: &Uuid| content.nests(ObjectId::from_uuid(*id), holder, levels);
        !ids.iter().all(fits)
    }

    /// Where in `holder` lies right below `below`, or on top of what it holds, `moved` aside.
    fn right_below(
        content: &CanvasContent,
        holder: Option<Uuid>,
        below: Option<Uuid>,
        moved: &[Uuid],
    ) -> Anchor {
        let mut held = Self::held_by(content, holder);
        held.retain(|id| !moved.contains(id) || Some(*id) == below);
        let above = below.and_then(|below| held.iter().position(|id| *id == below));
        match above.map(|above| above.checked_sub(1).map(|index| held[index])) {
            None => Anchor::End,
            Some(None) => Anchor::Start,
            Some(Some(next)) => Anchor::After(ObjectId::from_uuid(next)),
        }
    }

    /// What is gone once `ids` are, each with all it holds: they, the groups that leaves with
    /// nothing, and those beside them that had nothing already (`empty_beside`), but for `kept`,
    /// which more is put in.
    fn gone(
        content: &CanvasContent,
        ids: impl IntoIterator<Item = Uuid>,
        kept: &[Uuid],
    ) -> Vec<Uuid> {
        let mut gone: HashSet<Uuid> = (ids.into_iter())
            .filter(|id| Self::holder_of(content, *id).is_some())
            .collect();
        let empty = Self::empty_beside(content, &gone);
        gone.extend(empty.into_iter().filter(|id| !kept.contains(id)));
        let mut pending: Vec<Uuid> = gone.iter().copied().collect();
        let mut left: HashMap<Uuid, usize> = HashMap::new();
        while let Some(id) = pending.pop() {
            let Some(holder) = Self::holder_of(content, id).flatten() else {
                continue;
            };
            let left =
                (left.entry(holder)).or_insert_with(|| Self::held_by(content, Some(holder)).len());
            *left -= 1;
            if *left == 0
                && Self::is_group(content, holder)
                && !kept.contains(&holder)
                && gone.insert(holder)
            {
                pending.push(holder);
            }
        }
        let inside = |id: &Uuid| Self::holders(content, *id).any(|holder| gone.contains(&holder));
        let tops = gone.iter().copied().filter(|id| !inside(id));
        tops.collect()
    }

    /// The groups that hold nothing right beside one of `ids` or of what holds them, where people
    /// who group the same things at once leave them: no other is looked for, however many things
    /// there are.
    fn empty_beside(content: &CanvasContent, ids: &HashSet<Uuid>) -> Vec<Uuid> {
        let mut beside: HashMap<Option<Uuid>, HashSet<Uuid>> = HashMap::new();
        for id in ids {
            let mut at = Some(*id);
            while let Some(id) = at {
                let holder = Self::holder_of(content, id).flatten();
                let new = beside.entry(holder).or_default().insert(id);
                at = holder.filter(|_| new);
            }
        }
        let is_empty = |id: &Uuid| {
            Self::is_group(content, *id) && Self::held_by(content, Some(*id)).is_empty()
        };
        let mut empty = Vec::new();
        for (holder, touched) in beside {
            let held = Self::held_by(content, holder);
            for at in (0..held.len()).filter(|at| touched.contains(&held[*at])) {
                empty.extend(held[..at].iter().rev().take_while(|id| is_empty(id)));
                empty.extend(held[at + 1..].iter().take_while(|id| is_empty(id)));
            }
        }
        empty
    }

    /// The changes that remove the groups that `ids`, which the changes before them move, leave
    /// with nothing: each only if they did leave.
    fn emptied(content: &CanvasContent, ids: &[Uuid], into: &[Uuid]) -> Vec<Change> {
        let leaving: Vec<ObjectId> = ids.iter().copied().map(ObjectId::from_uuid).collect();
        (Self::gone(content, ids.iter().copied(), into).into_iter())
            .filter(|id| !ids.contains(id))
            .map(|id| content.removal(ObjectId::from_uuid(id), &leaving))
            .collect()
    }

    /// Adds what of `id` and all it holds can be removed, and answers whether all of it can: what
    /// is locked stays, and so does what holds it.
    fn unlocked(content: &CanvasContent, id: Uuid, ids: &mut Vec<Uuid>) -> bool {
        if content.field(ObjectId::from_uuid(id), Entity::LOCKED) {
            return false;
        }
        let at = ids.len();
        let mut all = true;
        for held in Self::held_by(content, Some(id)) {
            all &= Self::unlocked(content, held, ids);
        }
        if all {
            ids.truncate(at);
            ids.push(id);
        }
        all
    }

    /// What of `ids` and what they hold a person can remove: all but what is locked.
    fn removable(content: &CanvasContent, ids: &[Uuid]) -> Vec<Uuid> {
        let reader = CanvasReader::new(content);
        let mut going = Vec::new();
        for id in ids {
            if Self::holder_of(content, *id).is_some_and(|holder| !reader.within(holder).locked) {
                Self::unlocked(content, *id, &mut going);
            }
        }
        going
    }

    /// The changes that remove the entities of `going` with what they hold, locked or not, and the
    /// groups they leave empty, and leave the ends of what is bound to them where they are.
    /// Those stay bound: a removal may be refused or undone, and what is bound to nothing there is
    /// free.
    fn without(content: &CanvasContent, going: Vec<Uuid>) -> Vec<Change> {
        if going.is_empty() {
            return Vec::new();
        }
        let reader = CanvasReader::new(content);
        let tops = Self::gone(content, going, &[]);
        let removed: HashSet<Uuid> = (tops.iter())
            .flat_map(|id| Self::with_held(content, *id))
            .collect();
        let mut changes: Vec<Change> = (tops.iter())
            .map(|id| content.removal(ObjectId::from_uuid(*id), &[]))
            .collect();
        let goes = |binding: &Option<CanvasBinding>| {
            binding.is_some_and(|binding| removed.contains(&binding.entity))
        };
        for (object, held) in content.tree().objects() {
            if held.parent().and_then(Self::holder_at).is_none() {
                continue;
            }
            let (object, id) = (*object, object.as_uuid());
            let fields = content.fields_of(object);
            let ends = [
                fields.field(Entity::START_BINDING),
                fields.field(Entity::END_BINDING),
            ];
            if removed.contains(&id) || !ends.iter().any(goes) {
                continue;
            }
            let Some(stored) = reader.entity(id) else {
                continue;
            };
            let mut kept = stored.clone();
            kept.follow(|id| reader.entity(id));
            changes.extend(path_changes(object, &stored.path, &kept.path));
        }
        changes
    }

    fn repaint(
        content: &CanvasContent,
        id: Uuid,
        cells: impl FnOnce(&CanvasRaster) -> raster::Cells,
    ) -> Edit {
        Self::raster(content, id)
            .and_then(|held| raster::paint(ObjectId::from_uuid(id), cells(&held)))
            .into_iter()
            .collect()
    }

    fn resize(
        content: &CanvasContent,
        id: Uuid,
        width: u16,
        height: u16,
        anchor: CanvasRasterAnchor,
    ) -> Edit {
        let Some(held) = Self::raster(content, id) else {
            return Edit::default();
        };
        if !valid_dimension(width)
            || !valid_dimension(height)
            || (width == held.width() && height == held.height())
        {
            return Edit::default();
        }
        let object = ObjectId::from_uuid(id);
        let (old, new) = (
            held.bounds(),
            raster::resized(held.bounds(), width, height, anchor),
        );
        let area: CanvasArea = content.field(object, Entity::AREA);
        let pixel = CanvasPoint::new(
            area.size.x / f32::from(held.width()),
            area.size.y / f32::from(held.height()),
        );
        let resized = CanvasArea {
            min: CanvasPoint::new(
                area.min.x + (new.left - old.left) as f32 * pixel.x,
                area.min.y + (new.top - old.top) as f32 * pixel.y,
            ),
            size: CanvasPoint::new(f32::from(width) * pixel.x, f32::from(height) * pixel.y),
        };
        Edit(vec![
            Entity::PIXELS.reshape(object, new),
            Entity::AREA.set(object, &resized),
        ])
    }

    fn extend(content: &CanvasContent, object: ObjectId, samples: &[CanvasSample]) -> Edit {
        let Some(held) = content.series(object, Entity::STROKE) else {
            return Edit::default();
        };
        let Some(stroke) = CanvasReader::new(content).outline(object.as_uuid()) else {
            return Edit::default();
        };
        let added: Vec<CanvasSample> = (samples.iter())
            .map(|sample| sample.moved_to(stroke.inside(sample.at())))
            .collect();
        let steps = content.fields_of(object).field(Entity::STROKE);
        (Entity::STROKE.append(object, held, &PenStep::through(&steps, &added)))
            .into_iter()
            .collect()
    }

    pub fn rich_text(content: &CanvasContent, entity: Uuid) -> Option<&Rich> {
        content.rich(ObjectId::from_uuid(entity), Entity::TEXT)
    }

    pub fn retext(content: &CanvasContent, client: u64, entity: Uuid, text: &str) -> Option<Edit> {
        let held = Self::rich_text(content, entity)?.text.items();
        let wanted = text.as_bytes();
        let start = held
            .iter()
            .zip(wanted)
            .take_while(|(held, wanted)| held == wanted)
            .count();
        let end = held[start..]
            .iter()
            .rev()
            .zip(wanted[start..].iter().rev())
            .take_while(|(held, wanted)| held == wanted)
            .count();
        let op = Self::rich_text(content, entity)?.text.replace(
            client,
            start..held.len() - end,
            wanted[start..wanted.len() - end].to_vec(),
        )?;
        Some(Entity::TEXT.edit(ObjectId::from_uuid(entity), op).into())
    }

    fn reorder_to(holder: Option<Uuid>, current: &[Uuid], target: &[Uuid], moved: &[Uuid]) -> Edit {
        if current == target {
            return Edit::default();
        }
        let held: HashSet<Uuid> = current.iter().copied().collect();
        let moved: HashSet<Uuid> = moved.iter().copied().collect();
        let object_of = |entity: Uuid| held.contains(&entity).then(|| ObjectId::from_uuid(entity));
        let mut changes = Vec::new();
        for (index, entity) in target.iter().enumerate() {
            if !moved.contains(entity) {
                continue;
            }
            let Some(object) = object_of(*entity) else {
                continue;
            };
            let anchor = match index
                .checked_sub(1)
                .and_then(|previous| object_of(target[previous]))
            {
                Some(previous) => Anchor::After(previous),
                None => Anchor::Start,
            };
            changes.push(Self::move_to(holder, anchor, object));
        }
        Edit(changes)
    }
}

fn update_entity(
    content: &CanvasContent,
    held: &be_block_model::Item<Entity>,
    stored: &CanvasEntity,
    shown: &CanvasEntity,
    update: &CanvasEntity,
) -> Vec<Change> {
    let id = held.id;
    let mut changes = Vec::new();
    macro_rules! write {
        ($field:ident, $shown:expr, $update:expr) => {
            if $shown != $update {
                changes.push(Entity::$field.set(id, &$update));
            }
        };
    }
    write!(SHAPE, Some(shown.shape), Some(update.shape));
    let list = Canvas::list_in(stored.holder());
    if shown.position != update.position {
        changes.push(Entity::POSITION.set_in_list(list, id, &update.position));
    }
    if shown.rotation != update.rotation {
        changes.push(Entity::ROTATION.set_in_list(list, id, &update.rotation));
    }
    if update.shape.has_area() {
        write!(AREA, shown.area, update.area);
    }
    write!(BLOCK, shown.block.map(BlockRef), update.block.map(BlockRef));
    write!(SCALE, shown.scale, update.scale);
    // An end that is bound is where it was left: an edit of the path, or of what it is bound to,
    // leaves it where it shows.
    if shown.path != update.path || shown.bindings != update.bindings {
        changes.extend(path_changes(id, &stored.path, &update.path));
    }
    if shown.stroke != update.stroke
        && let Some(change) = content.series(id, Entity::STROKE).and_then(|stroke| {
            Entity::STROKE.update(id, stroke, &PenStep::through(&[], &update.stroke))
        })
    {
        changes.push(change);
    }
    write!(STRETCH, shown.stretch, update.stretch);
    write!(START_BINDING, shown.bindings[0], update.bindings[0]);
    write!(END_BINDING, shown.bindings[1], update.bindings[1]);
    write!(PLACEHOLDER, shown.placeholder, update.placeholder);
    let (was, text) = (shown.text_style, update.text_style);
    write!(TEXT_WEIGHT, was.weight, text.weight);
    write!(TEXT_ALIGN, was.alignment, text.alignment);
    write!(
        TEXT_VERTICAL_ALIGN,
        was.vertical_alignment,
        text.vertical_alignment
    );
    write!(LINE_HEIGHT, was.line_height, text.line_height);
    write!(WRAP, was.wrap, text.wrap);
    let (was, style) = (shown.style, update.style);
    write!(STROKE_COLOR, was.stroke_color, style.stroke_color);
    write!(FILL_COLOR, was.fill_color, style.fill_color);
    write!(FILL, was.fill, style.fill);
    write!(STROKE_WIDTH, was.stroke_width, style.stroke_width);
    write!(STROKE_STYLE, was.stroke_style, style.stroke_style);
    write!(LOOK, was.look, style.look);
    write!(ROUGHNESS, was.roughness, style.roughness);
    write!(OPACITY, was.opacity, style.opacity);
    write!(TEXT_SIZE, was.text_size, style.text_size);
    write!(CORNER_RADIUS, was.corner_radius, style.corner_radius);
    write!(START_ARROWHEAD, was.start_arrowhead, style.start_arrowhead);
    write!(END_ARROWHEAD, was.end_arrowhead, style.end_arrowhead);
    write!(SEED, was.seed, style.seed);
    write!(HIDDEN, shown.hidden, update.hidden);
    write!(LOCKED, shown.locked, update.locked);
    changes.extend(update_components(held, &update.components));
    changes
}

/// `component`'s links into the database `old`, now that it is `new`, or gone.
fn moved_links(component: &Item<Component>, old: Uuid, new: Option<Uuid>) -> Vec<Change> {
    let links = relinked(&component.links, old, new);
    links
        .map(|(link, linked)| Component::LINKS.put(component.id, &link, linked.as_ref()))
        .collect()
}

/// The changes that make the path of `entity`, which is `stored`, `wanted`: each point's alone, so
/// that two people who bend it in different places both do.
fn path_changes(
    entity: ObjectId,
    stored: &[CanvasPathPoint],
    wanted: &[CanvasPathPoint],
) -> Vec<Change> {
    let mut changes = Vec::new();
    let kept: HashSet<Uuid> = wanted.iter().map(|point| point.id).collect();
    let gone = stored.iter().filter(|point| !kept.contains(&point.id));
    changes.extend(gone.map(|point| Change::remove(ObjectId::from_uuid(point.id))));
    let held: HashMap<Uuid, &CanvasPathPoint> =
        stored.iter().map(|point| (point.id, point)).collect();
    let mut anchor = Anchor::Start;
    for point in wanted {
        let id = ObjectId::from_uuid(point.id);
        match held.get(&point.id) {
            Some(was) => {
                if was.at() != point.at() {
                    changes.push(PathPoint::AT.set(id, &point.at()));
                }
                if was.handle_in != point.handle_in {
                    changes.push(PathPoint::HANDLE_IN.set(id, &point.handle_in));
                }
                if was.handle_out != point.handle_out {
                    changes.push(PathPoint::HANDLE_OUT.set(id, &point.handle_out));
                }
            }
            None => {
                changes.push(Entity::PATH.insert_as(id, entity, anchor, &PathPoint::of(*point)))
            }
        }
        anchor = Anchor::After(id);
    }
    changes
}

fn update_components(held: &Item<Entity>, wanted: &[CanvasComponent]) -> Vec<Change> {
    let mut changes = Vec::new();
    for component in held.components.iter() {
        let Some(update) = wanted
            .iter()
            .find(|wanted| Some(BlockRef(wanted.schema_id)) == component.schema)
        else {
            changes.push(Change::remove(component.id));
            continue;
        };
        let (values, links) = stored(update.values.clone());
        for (field, value) in component.values.iter() {
            if values.get(field) != Some(value) {
                changes.push(Component::VALUES.put(component.id, field, values.get(field)));
            }
        }
        for (link, _) in component.links.iter() {
            if !links.contains_key(link) {
                changes.push(Component::LINKS.put(component.id, link, None));
            }
        }
        for (field, _) in component.values.unread() {
            if !update.unread.contains_key(field) && !update.values.contains_key(field) {
                changes.push(Component::VALUES.put(component.id, field, None));
            }
        }
        for (link, _) in component.links.unread() {
            if !update.unread.contains_key(&link.field) && !links.contains_key(link) {
                changes.push(Component::LINKS.put(component.id, link, None));
            }
        }
        for (field, value) in values.iter() {
            if !component.values.contains_key(field) {
                changes.push(Component::VALUES.put(component.id, field, Some(value)));
            }
        }
        for (link, linked) in links.iter() {
            if !component.links.contains_key(link) {
                changes.push(Component::LINKS.put(component.id, link, Some(linked)));
            }
        }
    }
    for component in wanted {
        if !held
            .components
            .iter()
            .any(|existing| existing.schema == Some(BlockRef(component.schema_id)))
        {
            changes.push(Entity::COMPONENTS.insert_as(
                Component::id(held.id, component.schema_id),
                held.id,
                Anchor::End,
                &Component::of(component),
            ));
        }
    }
    changes
}

fn reordered(order: &[Uuid], ids: &[Uuid], movement: CanvasLayerMove) -> Vec<Uuid> {
    let selected: HashSet<_> = ids.iter().copied().collect();
    let mut order = order.to_vec();
    match movement {
        CanvasLayerMove::BringToFront => {
            let (mut back, front): (Vec<_>, Vec<_>) =
                order.into_iter().partition(|id| !selected.contains(id));
            back.extend(front);
            order = back;
        }
        CanvasLayerMove::ForwardOne => {
            for index in (0..order.len().saturating_sub(1)).rev() {
                if selected.contains(&order[index]) && !selected.contains(&order[index + 1]) {
                    order.swap(index, index + 1);
                }
            }
        }
        CanvasLayerMove::BackOne => {
            for index in 1..order.len() {
                if selected.contains(&order[index]) && !selected.contains(&order[index - 1]) {
                    order.swap(index - 1, index);
                }
            }
        }
        CanvasLayerMove::SendToBack => {
            let (mut back, front): (Vec<_>, Vec<_>) =
                order.into_iter().partition(|id| selected.contains(id));
            back.extend(front);
            order = back;
        }
    }
    order
}

impl Root for Canvas {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x696e_6669_6e69_7465_2d63_616e_7661_7301);

    /// One document: the text of each item that holds some, back to front, one per line.
    fn search_text_in(
        document: &be_block_model::Document<Self>,
        _: &std::collections::HashSet<be_block_content::PartRef>,
    ) -> Vec<be_block_content::SearchDocument> {
        let texts: Vec<String> = (Self::ids(document).into_iter())
            .map(|id| {
                document
                    .fields_of(ObjectId::from_uuid(id))
                    .field(Entity::TEXT)
            })
            .map(|text| text.to_str_lossy().trim().to_owned())
            .filter(|text| !text.is_empty())
            .collect();
        vec![be_block_content::SearchDocument::whole(texts.join("\n"))]
    }

    fn undoable(change: &Change) -> bool {
        !matches!(
            change,
            Change::Set { object, field, .. }
                if *object == ObjectId::ROOT && *field == Self::PROFILE.index()
        )
    }

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        match change {
            ChildChange::Add(_) | ChildChange::Reorder { .. } => None,
            ChildChange::Delete(old) => {
                let mut changes = Vec::new();
                let mut gone = Vec::new();
                for held in document.referencing::<Entity>(old) {
                    if held.block == Some(BlockRef(old)) {
                        gone.push(held.id.as_uuid());
                        continue;
                    }
                    for component in held.components.iter() {
                        if component.schema == Some(BlockRef(old)) {
                            changes.push(Change::remove(component.id));
                            continue;
                        }
                        for (field, value) in component.values.iter() {
                            if *value == DatabaseValue::Block(old) {
                                changes.push(Component::VALUES.put(component.id, field, None));
                            }
                        }
                        changes.extend(moved_links(component, old, None));
                    }
                }
                // A lock binds what a person does here, not the block, which is gone.
                changes.extend(Self::without(document, gone));
                Some(Edit(changes))
            }
            ChildChange::Replace { old, new } => {
                let mut changes = Vec::new();
                for held in document.referencing::<Entity>(old) {
                    if held.block == Some(BlockRef(old)) {
                        changes.push(Entity::BLOCK.set(held.id, &Some(BlockRef(new))));
                    }
                    let existing = held
                        .components
                        .iter()
                        .find(|component| component.schema == Some(BlockRef(new)));
                    for component in held.components.iter() {
                        let mut id = component.id;
                        if component.schema == Some(BlockRef(old)) {
                            match existing {
                                Some(existing) => {
                                    for (field, value) in component.values.iter() {
                                        if !existing.values.contains_key(field) {
                                            changes.push(Component::VALUES.put(
                                                existing.id,
                                                field,
                                                Some(value),
                                            ));
                                        }
                                    }
                                    for (link, linked) in component.links.iter() {
                                        let field = link.field;
                                        if !existing.links.keys().any(|held| held.field == field) {
                                            changes.push(Component::LINKS.put(
                                                existing.id,
                                                link,
                                                Some(linked),
                                            ));
                                        }
                                    }
                                    changes.push(Change::remove(component.id));
                                }
                                // Written again it would lose what this build does not read of it.
                                None if component.misread.is_some() => {
                                    changes.push(Component::SCHEMA.set(id, &Some(BlockRef(new))))
                                }
                                // By the id of its new schema, so that the old one can be added
                                // again.
                                None => {
                                    id = Component::id(held.id, new);
                                    let made = Component {
                                        schema: Some(BlockRef(new)),
                                        ..Component::clone(component)
                                    };
                                    changes.push(Entity::COMPONENTS.insert_as(
                                        id,
                                        held.id,
                                        Anchor::After(component.id),
                                        &made,
                                    ));
                                    changes.push(Change::remove(component.id));
                                }
                            }
                        }
                        for (field, value) in component.values.iter() {
                            if *value == DatabaseValue::Block(old) {
                                changes.push(Component::VALUES.put(
                                    id,
                                    field,
                                    Some(&DatabaseValue::Block(new)),
                                ));
                            }
                        }
                        changes.extend(moved_links(component, old, Some(new)));
                    }
                }
                Some(Edit(changes))
            }
        }
    }
}

pub fn normalized_entity(mut entity: CanvasEntity) -> CanvasEntity {
    let mut transform = entity.transform();
    // As upright as what holds it.
    let upright = entity.within.space.rotation;
    match entity.shape {
        CanvasShape::Editor => {
            transform.rotation = upright;
            if !entity.scale.is_finite() || entity.scale <= 0.0 {
                entity.scale = 1.0;
            }
        }
        CanvasShape::Raster => transform.rotation = upright,
        CanvasShape::Frame => {
            transform.rotation = upright;
            let size = &mut transform.size;
            for side in [&mut size.x, &mut size.y] {
                *side = match side.is_finite() {
                    true => side.abs().max(1.0),
                    false => 100.0,
                };
            }
        }
        _ => {}
    }
    entity.set_transform(transform);
    entity
}

impl CanvasEntity {
    /// Every block the entity names, in one fixed order: the block it shows,
    /// then each component's schema and the blocks and databases its values
    /// name. A copy moves these into a clip's refs and a paste back out.
    pub fn blocks_mut(&mut self) -> Vec<&mut Uuid> {
        let mut blocks: Vec<&mut Uuid> = self.block.iter_mut().collect();
        for component in &mut self.components {
            blocks.push(&mut component.schema_id);
            for value in component.values.values_mut() {
                match value {
                    CellValue::Value(DatabaseValue::Block(block)) => blocks.push(block),
                    CellValue::Links(rows) => {
                        blocks.extend(rows.iter_mut().map(|row| &mut row.database));
                    }
                    CellValue::Value(_) => {}
                }
            }
        }
        blocks
    }

    pub fn new(shape: CanvasShape, transform: CanvasTransform) -> Self {
        Self {
            position: transform.center,
            rotation: transform.rotation,
            area: CanvasArea::centered(CanvasPoint::default(), transform.size),
            ..Self::blank(Uuid::new_v4(), shape)
        }
    }

    /// One of no size, with nothing said of it.
    fn blank(id: Uuid, shape: CanvasShape) -> Self {
        Self {
            id,
            position: CanvasPoint::default(),
            rotation: 0.0,
            within: CanvasWithin::default(),
            area: CanvasArea::default(),
            shape,
            block: None,
            scale: 1.0,
            path: Vec::new(),
            stroke: Vec::new(),
            stretch: CanvasStretch::default(),
            bindings: [None, None],
            text: RichText::default(),
            placeholder: String::new(),
            text_style: CanvasTextStyle::default(),
            style: CanvasStyle {
                seed: id.as_u128() as u32,
                ..CanvasStyle::default()
            },
            hidden: false,
            locked: false,
            misread: None,
            components: Vec::new(),
        }
    }

    pub fn raster(center: CanvasPoint, width: u16, height: u16) -> Self {
        Self::new(
            CanvasShape::Raster,
            CanvasTransform::raster(center, width, height),
        )
    }

    /// A path through `points` of the canvas.
    pub fn path(points: &[CanvasPoint]) -> Self {
        let mut path = Self::blank_at(CanvasShape::Path, points.first().copied());
        let points = points
            .iter()
            .map(|at| CanvasPathPoint::new(path.inside(*at)));
        path.set_points(points.collect());
        path
    }

    /// The same under the name `id`, and its points under names made from it: a copy, or one that
    /// is made anew for each step of a drag.
    pub fn with_id(mut self, id: Uuid) -> Self {
        self.id = id;
        for (index, point) in (1_u128..).zip(&mut self.path) {
            point.id = Uuid::from_u128(id.as_u128() ^ (index << 64));
        }
        self
    }

    /// What a pen that went through `samples` of the canvas leaves, seen as large as `zoom` when it
    /// was drawn. It is kept to the 32nd of a point of what was seen, or finer.
    pub fn pen(samples: &[CanvasSample], zoom: f32) -> Self {
        let first = samples.first().map(|first| first.at());
        let mut stroke = Self::blank_at(CanvasShape::Freehand, first);
        // A power of two, so whole units stay whole.
        let step = (-(zoom * PEN_STEPS_A_POINT).log2().ceil()).exp2();
        stroke.stretch = CanvasStretch {
            by: CanvasPoint::new(step, step),
            ..CanvasStretch::default()
        }
        .told();
        stroke.stroke = (samples.iter())
            .map(|sample| PenPlace::of(sample.moved_to(stroke.inside(sample.at()))).sample())
            .collect();
        stroke.surround_points();
        stroke
    }

    /// One whose space begins at `first`.
    fn blank_at(shape: CanvasShape, first: Option<CanvasPoint>) -> Self {
        Self {
            position: first.unwrap_or_default(),
            ..Self::blank(Uuid::new_v4(), shape)
        }
    }

    /// Its box on the canvas, before it is turned about the middle of it.
    pub fn transform(&self) -> CanvasTransform {
        CanvasTransform::new(
            self.space().outside(self.area.center()),
            self.area.size,
            self.space().rotation,
        )
    }

    /// Puts it in the box `transform`. A move leaves its own space as it is, and a change of size
    /// leaves that where it lies, so each is written apart from the other.
    pub fn set_transform(&mut self, transform: CanvasTransform) {
        let was = self.transform();
        if transform == was {
            return;
        }
        let turned = transform.rotation != was.rotation;
        self.rotation = transform.rotation - self.within.space.rotation;
        if transform.size != was.size {
            let center = match turned {
                true => self.area.center(),
                false => self.space().inside(transform.center),
            };
            let area = CanvasArea::centered(center, transform.size);
            let old = std::mem::replace(&mut self.area, area);
            if self.shape.has_points() {
                self.stretch = self.stretch.carried(old, area, self.flat());
                self.surround_points();
            }
        } else if !turned {
            self.shift(CanvasPoint::new(
                transform.center.x - was.center.x,
                transform.center.y - was.center.y,
            ));
        }
        if turned {
            let middle = self.space().outside(self.area.center());
            self.shift(CanvasPoint::new(
                transform.center.x - middle.x,
                transform.center.y - middle.y,
            ));
        }
    }

    /// Moves it by `by` on the canvas.
    pub fn shift(&mut self, by: CanvasPoint) {
        let by = rotated(by, -self.within.space.rotation);
        self.position = CanvasPoint::new(self.position.x + by.x, self.position.y + by.y);
    }

    /// Moves the middle of its box to `center`.
    pub fn center_at(&mut self, center: CanvasPoint) {
        self.set_transform(CanvasTransform {
            center,
            ..self.transform()
        });
    }

    /// Makes its box `size` about the middle of it.
    pub fn set_size(&mut self, size: CanvasPoint) {
        self.set_transform(CanvasTransform {
            size,
            ..self.transform()
        });
    }

    /// Turns it about the middle of its box, to `rotation`.
    pub fn turn_to(&mut self, rotation: f32) {
        self.set_transform(CanvasTransform {
            rotation,
            ..self.transform()
        });
    }

    /// `at` among the points it is made of (`points`), on the canvas.
    fn outside(&self, at: CanvasPoint) -> CanvasPoint {
        self.space().outside(self.stretch.outside(at))
    }

    /// `at` of the canvas, among the points it is made of (`points`).
    pub fn inside(&self, at: CanvasPoint) -> CanvasPoint {
        self.stretch.inside(self.space().inside(at))
    }

    /// Puts it into what `within` says, where it shows.
    fn put_within(&mut self, within: CanvasWithin) {
        let space = self.space();
        self.within = within;
        self.position = within.space.inside(space.position);
        self.rotation = space.rotation - within.space.rotation;
    }

    pub fn is_group(&self) -> bool {
        self.shape == CanvasShape::Group
    }

    pub fn is_frame(&self) -> bool {
        self.shape == CanvasShape::Frame
    }

    /// Whether it is there to hold things: a group those it is made of, a frame what lies on it.
    pub fn is_holder(&self) -> bool {
        self.is_group() || self.is_frame()
    }

    /// A path's points as they were drawn: a move, a turn and a resize leave them.
    pub fn points(&self) -> &[CanvasPathPoint] {
        &self.path
    }

    pub fn set_points(&mut self, points: Vec<CanvasPathPoint>) {
        self.path = points;
        self.surround_points();
    }

    /// A path's points on the canvas.
    pub fn world_points(&self) -> Vec<CanvasPathPoint> {
        let rotation = self.space().rotation;
        let handle = |by: CanvasPoint| rotated(self.stretch.along(by), rotation);
        (self.path.iter())
            .map(|point| CanvasPathPoint {
                handle_in: point.handle_in.map(handle),
                handle_out: point.handle_out.map(handle),
                ..point.moved_to(self.outside(point.at()))
            })
            .collect()
    }

    /// What the pen went through as it was drawn, as `points` are.
    pub fn stroke(&self) -> &[CanvasSample] {
        &self.stroke
    }

    /// What the pen went through, on the canvas.
    pub fn world_stroke(&self) -> Vec<CanvasSample> {
        let (space, stretch) = (self.space(), self.stretch);
        (self.stroke.iter())
            .map(|sample| sample.moved_to(space.outside(stretch.outside(sample.at()))))
            .collect()
    }

    /// The points on the canvas its bounds there are around.
    pub fn edges(&self) -> Vec<CanvasPoint> {
        let edges: Vec<CanvasPoint> = match self.shape {
            CanvasShape::Path => (self.world_points().iter())
                .flat_map(|point| point.reach())
                .collect(),
            CanvasShape::Freehand => (self.world_stroke().iter())
                .map(|sample| sample.at())
                .collect(),
            _ => Vec::new(),
        };
        match edges.is_empty() {
            true => self.transform().corners().to_vec(),
            false => edges,
        }
    }

    /// Whether the points it is made of have next to no size, along x and along y.
    fn flat(&self) -> [bool; 2] {
        let far = |along: fn(CanvasPoint) -> f32| {
            let (low, high) = (self.reach().map(along))
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                    (low.min(at), high.max(at))
                });
            high - low
        };
        let (x, y) = (far(|at| at.x), far(|at| at.y));
        [x <= y * 0.001, y <= x * 0.001]
    }

    fn surround_points(&mut self) {
        if self.shape.has_points() {
            self.area = CanvasArea::around(self.reach());
        }
    }

    /// Where all the points it is made of reach in its own space.
    fn reach(&self) -> impl Iterator<Item = CanvasPoint> {
        let path = self.path.iter().flat_map(|point| point.reach());
        let stroke = self.stroke.iter().map(|sample| sample.at());
        path.chain(stroke).map(|at| self.stretch.outside(at))
    }

    /// It with each of its numbers as it reads (`told`), and its box around its points.
    fn settled(mut self) -> Self {
        self.position = self.position.told();
        self.rotation = told(self.rotation, 0.0);
        self.area = CanvasArea {
            min: self.area.min.told(),
            size: self.area.size.told(),
        };
        self.scale = told(self.scale, 1.0);
        self.stretch = self.stretch.told();
        for point in &mut self.path {
            *point = CanvasPathPoint {
                handle_in: point.handle_in.map(CanvasPoint::told),
                handle_out: point.handle_out.map(CanvasPoint::told),
                ..point.moved_to(point.at().told())
            };
        }
        for sample in &mut self.stroke {
            *sample = CanvasSample::new(sample.at().told(), told(sample.pressure, 0.0));
        }
        for binding in self.bindings.iter_mut().flatten() {
            binding.anchor = binding.anchor.told();
        }
        let (style, plain) = (&mut self.style, CanvasStyle::default());
        style.stroke_width = told(style.stroke_width, plain.stroke_width);
        style.roughness = told(style.roughness, plain.roughness);
        style.opacity = told(style.opacity, plain.opacity);
        style.corner_radius = told(style.corner_radius, plain.corner_radius);
        let line_height = CanvasTextStyle::default().line_height;
        self.text_style.line_height = told(self.text_style.line_height, line_height);
        self.surround_points();
        self
    }

    pub fn follow(&mut self, target: impl Fn(Uuid) -> Option<CanvasEntity>) {
        if self.shape != CanvasShape::Path || self.path.len() < 2 {
            return;
        }
        let targets = self.bindings.map(|binding| {
            let binding = binding?;
            let target = target(binding.entity)
                .filter(|target| target.id != self.id && target.shape.bindable())?;
            let anchor = target.transform().to_world(binding.anchor);
            Some((target, anchor))
        });
        if targets.iter().all(Option::is_none) {
            return;
        }
        let last = self.path.len() - 1;
        let ends = [0, last];
        let neighbours = [1, last - 1];
        let mut points = self.path.clone();
        for end in 0..2 {
            let Some((target, anchor)) = &targets[end] else {
                continue;
            };
            let neighbour = match (points.len(), &targets[1 - end]) {
                (2, Some((_, other))) => *other,
                _ => self.outside(points[neighbours[end]].at()),
            };
            let reached = self.inside(target.outline_toward(neighbour, *anchor));
            points[ends[end]] = points[ends[end]].moved_to(reached);
        }
        self.set_points(points);
    }

    pub fn outline_toward(&self, from: CanvasPoint, to: CanvasPoint) -> CanvasPoint {
        let transform = self.transform();
        let inside = |world: CanvasPoint| self.shape.contains_local(transform.to_local(world));
        if inside(from) || !inside(to) {
            return to;
        }
        let (mut outside, mut within) = (from, to);
        for _ in 0..24 {
            let middle =
                CanvasPoint::new((outside.x + within.x) * 0.5, (outside.y + within.y) * 0.5);
            match inside(middle) {
                true => within = middle,
                false => outside = middle,
            }
        }
        let delta = CanvasPoint::new(to.x - from.x, to.y - from.y);
        let length = delta.x.hypot(delta.y).max(f32::EPSILON);
        let gap = BINDING_GAP.min((from.x - outside.x).hypot(from.y - outside.y));
        CanvasPoint::new(
            outside.x - delta.x / length * gap,
            outside.y - delta.y / length * gap,
        )
    }
}

pub type CanvasContent = Document<Canvas>;
