use std::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

mod pieces;
mod region;
pub mod touching;

pub use region::Region;

/// How far apart two edges may be and still count as one: half a point, under what rounding
/// to pixels moves an edge.
pub const SLACK: f32 = 0.5;

/// Each corner's radius (top left, top right, bottom right, bottom left) as a rect that is `size`
/// large has it: all smaller by as much as the two along any side need to fit on it, as in CSS. So
/// a corner beside a square one may be as large as the side.
pub fn fitted_radii(size: [f64; 2], radii: [f32; 4]) -> [f64; 4] {
    let radii = radii.map(|radius| f64::from(radius).max(0.0));
    let [width, height] = size.map(|length| length.max(0.0));
    let least = [width, height, width, height]
        .into_iter()
        .enumerate()
        .map(|(side, length)| (length, radii[side] + radii[(side + 1) % 4]))
        .filter(|(length, both)| both > length)
        .map(|(length, both)| length / both)
        .fold(1.0, f64::min);
    radii.map(|radius| radius * least)
}

#[derive(Clone, Copy, PartialEq, Default, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self::new(0.0, 0.0);
    pub const INFINITY: Self = Self::new(f32::INFINITY, f32::INFINITY);

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub const fn splat(value: f32) -> Self {
        Self::new(value, value)
    }

    pub fn max(self, other: Self) -> Self {
        Self::new(self.x.max(other.x), self.y.max(other.y))
    }

    pub fn min(self, other: Self) -> Self {
        Self::new(self.x.min(other.x), self.y.min(other.y))
    }

    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    pub fn longest_side(self) -> f32 {
        self.x.max(self.y)
    }

    pub fn shortest_side(self) -> f32 {
        self.x.min(self.y)
    }
}

pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

impl Add for Vec2 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Vec2 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Self;

    fn mul(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
}

impl Mul<Vec2> for Vec2 {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        Self::new(self.x * other.x, self.y * other.y)
    }
}

impl Div<f32> for Vec2 {
    type Output = Self;

    fn div(self, divisor: f32) -> Self {
        Self::new(self.x / divisor, self.y / divisor)
    }
}

impl Neg for Vec2 {
    type Output = Self;

    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, other: Self) {
        self.x += other.x;
        self.y += other.y;
    }
}

impl SubAssign for Vec2 {
    fn sub_assign(&mut self, other: Self) {
        self.x -= other.x;
        self.y -= other.y;
    }
}

impl MulAssign<f32> for Vec2 {
    fn mul_assign(&mut self, factor: f32) {
        self.x *= factor;
        self.y *= factor;
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Pos2 {
    pub x: f32,
    pub y: f32,
}

impl Pos2 {
    pub const ZERO: Self = Self::new(0.0, 0.0);

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub const fn to_vec2(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

pub const fn pos2(x: f32, y: f32) -> Pos2 {
    Pos2::new(x, y)
}

impl Add<Vec2> for Pos2 {
    type Output = Self;

    fn add(self, offset: Vec2) -> Self {
        Self::new(self.x + offset.x, self.y + offset.y)
    }
}

impl AddAssign<Vec2> for Pos2 {
    fn add_assign(&mut self, offset: Vec2) {
        self.x += offset.x;
        self.y += offset.y;
    }
}

impl Sub<Vec2> for Pos2 {
    type Output = Self;

    fn sub(self, offset: Vec2) -> Self {
        Self::new(self.x - offset.x, self.y - offset.y)
    }
}

impl Sub for Pos2 {
    type Output = Vec2;

    fn sub(self, other: Self) -> Vec2 {
        Vec2::new(self.x - other.x, self.y - other.y)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Rect {
    pub min: Pos2,
    pub max: Pos2,
}

impl Rect {
    pub const ZERO: Self = Self {
        min: Pos2::ZERO,
        max: Pos2::ZERO,
    };

    pub const NOTHING: Self = Self {
        min: Pos2::new(f32::INFINITY, f32::INFINITY),
        max: Pos2::new(f32::NEG_INFINITY, f32::NEG_INFINITY),
    };

    pub const EVERYTHING: Self = Self {
        min: Pos2::new(f32::NEG_INFINITY, f32::NEG_INFINITY),
        max: Pos2::new(f32::INFINITY, f32::INFINITY),
    };

    pub const fn from_min_max(min: Pos2, max: Pos2) -> Self {
        Self { min, max }
    }

    pub fn from_min_size(min: Pos2, size: Vec2) -> Self {
        Self {
            min,
            max: min + size,
        }
    }

    pub fn left(&self) -> f32 {
        self.min.x
    }

    pub fn right(&self) -> f32 {
        self.max.x
    }

    pub fn top(&self) -> f32 {
        self.min.y
    }

    pub fn bottom(&self) -> f32 {
        self.max.y
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn from_center_size(center: Pos2, size: Vec2) -> Self {
        Self::from_min_size(center - size * 0.5, size)
    }

    pub fn from_points(points: &[Pos2]) -> Self {
        points.iter().fold(Self::NOTHING, |rect, point| Self {
            min: Pos2::new(rect.min.x.min(point.x), rect.min.y.min(point.y)),
            max: Pos2::new(rect.max.x.max(point.x), rect.max.y.max(point.y)),
        })
    }

    pub fn left_top(&self) -> Pos2 {
        self.min
    }

    pub fn right_top(&self) -> Pos2 {
        Pos2::new(self.max.x, self.min.y)
    }

    pub fn right_bottom(&self) -> Pos2 {
        self.max
    }

    pub fn left_bottom(&self) -> Pos2 {
        Pos2::new(self.min.x, self.max.y)
    }

    pub fn center(&self) -> Pos2 {
        Pos2::new(
            (self.min.x + self.max.x) / 2.0,
            (self.min.y + self.max.y) / 2.0,
        )
    }

    pub fn contains(&self, point: Pos2) -> bool {
        point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y
    }

    pub fn contains_half_open(&self, point: Pos2) -> bool {
        point.x >= self.min.x
            && point.x < self.max.x
            && point.y >= self.min.y
            && point.y < self.max.y
    }

    pub fn contains_rect(&self, other: Self) -> bool {
        self.min.x <= other.min.x
            && self.min.y <= other.min.y
            && self.max.x >= other.max.x
            && self.max.y >= other.max.y
    }

    pub fn expand(&self, amount: f32) -> Self {
        Self {
            min: self.min - Vec2::splat(amount),
            max: self.max + Vec2::splat(amount),
        }
    }

    pub fn shrink(&self, amount: f32) -> Self {
        self.expand(-amount)
    }

    pub fn expand2(&self, amount: Vec2) -> Self {
        Self {
            min: self.min - amount,
            max: self.max + amount,
        }
    }

    pub fn union(&self, other: Self) -> Self {
        Self {
            min: Pos2::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Pos2::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }

    pub fn intersect(&self, other: Self) -> Self {
        Self {
            min: Pos2::new(self.min.x.max(other.min.x), self.min.y.max(other.min.y)),
            max: Pos2::new(self.max.x.min(other.max.x), self.max.y.min(other.max.y)),
        }
    }

    pub fn scaled(&self, factor: f32) -> Self {
        Self::from_min_max(
            pos2(self.min.x * factor, self.min.y * factor),
            pos2(self.max.x * factor, self.max.y * factor),
        )
    }

    pub fn translate(&self, offset: Vec2) -> Self {
        Self {
            min: self.min + offset,
            max: self.max + offset,
        }
    }

    pub fn intersects(&self, other: Self) -> bool {
        self.min.x < other.max.x
            && other.min.x < self.max.x
            && self.min.y < other.max.y
            && other.min.y < self.max.y
    }

    pub fn is_positive(&self) -> bool {
        self.min.x < self.max.x && self.min.y < self.max.y
    }

    /// Where this rect goes so that `grip`, measured from its top-left corner, lies on one of
    /// `areas`: where it is when it already does (to within half a point), else the nearest such
    /// place on `home`. The rest of the rect may hang off any edge. A grip larger than `home`
    /// keeps its top-left corner on `home`'s.
    pub fn grabbable(&self, grip: Vec2, areas: &[Rect], home: Rect) -> Pos2 {
        let held = Rect::from_min_size(self.min, grip);
        let reached = areas.iter().any(|area| {
            let shared = area.intersect(held);
            shared.width() >= grip.x - SLACK && shared.height() >= grip.y - SLACK
        });
        if reached {
            return self.min;
        }
        let x = self.min.x.min(home.max.x - grip.x).max(home.min.x);
        let y = self.min.y.min(home.max.y - grip.y).max(home.min.y);
        Pos2::new(x, y)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rotation {
    pub pivot: Pos2,
    pub angle: f32,
}

impl Rotation {
    pub const NONE: Self = Self {
        pivot: Pos2::ZERO,
        angle: 0.0,
    };

    pub const fn new(pivot: Pos2, angle: f32) -> Self {
        Self { pivot, angle }
    }

    pub fn turns(self) -> bool {
        self.angle != 0.0
    }

    pub fn apply(self, point: Pos2) -> Pos2 {
        self.turn(point, self.angle)
    }

    pub fn undo(self, point: Pos2) -> Pos2 {
        self.turn(point, -self.angle)
    }

    pub fn bounds(self, rect: Rect) -> Rect {
        if !self.turns() {
            return rect;
        }
        let corners = [
            rect.min,
            pos2(rect.max.x, rect.min.y),
            rect.max,
            pos2(rect.min.x, rect.max.y),
        ]
        .map(|corner| self.apply(corner));
        let mut bounds = Rect::from_min_max(corners[0], corners[0]);
        for corner in corners {
            bounds = bounds.union(Rect::from_min_max(corner, corner));
        }
        bounds
    }

    pub fn translate(self, offset: Vec2) -> Self {
        if !self.turns() {
            return self;
        }
        Self {
            pivot: self.pivot + offset,
            angle: self.angle,
        }
    }

    pub fn then(self, inner: Rotation) -> Self {
        if !inner.turns() {
            return self;
        }
        if !self.turns() {
            return inner;
        }
        let angle = self.angle + inner.angle;
        let moved = self.apply(inner.apply(Pos2::ZERO));
        let (sin, cos) = angle.sin_cos();
        let (a, b) = (1.0 - cos, sin);
        let det = a * a + b * b;
        if det < 1e-12 {
            return Rotation::NONE;
        }
        let pivot = pos2(
            (a * moved.x - b * moved.y) / det,
            (b * moved.x + a * moved.y) / det,
        );
        Self { pivot, angle }
    }

    pub fn scaled(self, scale: f32) -> Self {
        Self {
            pivot: pos2(self.pivot.x * scale, self.pivot.y * scale),
            angle: self.angle,
        }
    }

    fn turn(self, point: Pos2, angle: f32) -> Pos2 {
        if angle == 0.0 {
            return point;
        }
        let (sin, cos) = angle.sin_cos();
        let x = point.x - self.pivot.x;
        let y = point.y - self.pivot.y;
        pos2(
            self.pivot.x + x * cos - y * sin,
            self.pivot.y + x * sin + y * cos,
        )
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CanvasView {
    pub origin: Pos2,
    pub scale: f32,
}

impl CanvasView {
    pub fn new(origin: Pos2, scale: f32) -> Self {
        Self { origin, scale }
    }

    pub fn from_corner(corner: Pos2, scale: f32) -> Self {
        Self::new(pos2(-corner.x * scale, -corner.y * scale), scale)
    }

    pub fn to_screen(self, point: Pos2) -> Pos2 {
        pos2(
            self.origin.x + point.x * self.scale,
            self.origin.y + point.y * self.scale,
        )
    }

    pub fn to_canvas(self, point: Pos2) -> Pos2 {
        pos2(
            (point.x - self.origin.x) / self.scale,
            (point.y - self.origin.y) / self.scale,
        )
    }

    pub fn rect_to_screen(self, rect: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(rect.min), self.to_screen(rect.max))
    }

    pub fn rect_to_canvas(self, rect: Rect) -> Rect {
        Rect::from_min_max(self.to_canvas(rect.min), self.to_canvas(rect.max))
    }
}

/// A side of a rect.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Side {
    Left,
    Right,
    Above,
    Below,
}

impl Side {
    pub fn direction(self) -> Direction {
        match self {
            Side::Left | Side::Right => Direction::Horizontal,
            Side::Above | Side::Below => Direction::Vertical,
        }
    }

    /// Whether this side comes first along its direction (left, above).
    pub fn leads(self) -> bool {
        matches!(self, Side::Left | Side::Above)
    }

    /// The side of `rect` nearest `pos`, each measured as a fraction of `rect`'s width or
    /// height, so a corner splits along its diagonal: ties go to the first of left, right,
    /// above, below.
    pub fn nearest(rect: Rect, pos: Pos2) -> Option<Side> {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return None;
        }
        let sides = [
            ((pos.x - rect.min.x) / rect.width(), Side::Left),
            ((rect.max.x - pos.x) / rect.width(), Side::Right),
            ((pos.y - rect.min.y) / rect.height(), Side::Above),
            ((rect.max.y - pos.y) / rect.height(), Side::Below),
        ];
        sides
            .into_iter()
            .reduce(|nearest, side| match side.0 < nearest.0 {
                true => side,
                false => nearest,
            })
            .map(|(_, side)| side)
    }
}

/// Which way a row of things runs: across, or down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Horizontal,
    Vertical,
}

impl Direction {
    /// The other one.
    pub fn across(self) -> Self {
        match self {
            Direction::Horizontal => Direction::Vertical,
            Direction::Vertical => Direction::Horizontal,
        }
    }

    pub fn axes(self, main: f32, cross: f32) -> Vec2 {
        match self {
            Direction::Horizontal => vec2(main, cross),
            Direction::Vertical => vec2(cross, main),
        }
    }

    pub fn main(self, size: Vec2) -> f32 {
        self.main_and_cross(size).0
    }

    pub fn main_and_cross(self, size: Vec2) -> (f32, f32) {
        match self {
            Direction::Horizontal => (size.x, size.y),
            Direction::Vertical => (size.y, size.x),
        }
    }
}

#[cfg(test)]
mod tests;
