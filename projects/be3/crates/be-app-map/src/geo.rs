use std::f64::consts::PI;

use be_sdk_beui::beui::{Pos2, Rect};
use be_type_map::{MAX_LATITUDE, MapCoordinate, MapRegion};

/// How large the world is at 100%, and the longer side of a map placed as large as it wants.
pub(crate) const WORLD_POINTS: f32 = 1024.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct MapView {
    origin: [f64; 2],
    size: f64,
}

impl MapView {
    /// The world as its camera is over it.
    pub(crate) const WORLD: Self = Self {
        origin: [0.0; 2],
        size: WORLD_POINTS as f64,
    };

    pub(crate) fn covering(region: MapRegion, rect: Rect, max_size: f64) -> Self {
        let normalized = normalized_rect(region);
        let size = (f64::from(rect.width()) / normalized.width())
            .max(f64::from(rect.height()) / normalized.height())
            .clamp(1.0, max_size);
        let center = normalized.center();
        Self {
            origin: [
                f64::from(rect.center().x) - center[0] * size,
                f64::from(rect.center().y) - center[1] * size,
            ],
            size,
        }
    }

    pub(crate) fn anchored(self, anchor: [f64; 2]) -> Self {
        Self {
            origin: [self.origin[0] - anchor[0], self.origin[1] - anchor[1]],
            size: self.size,
        }
    }

    pub(crate) fn size(self) -> f64 {
        self.size
    }

    pub(crate) fn tile_anchor(self, zoom: u8, point: [f64; 2]) -> [f64; 2] {
        let side = self.size / f64::from(1u32 << zoom);
        let snap = |axis: usize| {
            let steps = ((point[axis] - self.origin[axis]) / side).floor();
            self.origin[axis] + steps * side
        };
        [snap(0), snap(1)]
    }

    pub(crate) fn normalized_position(self, normalized: [f64; 2]) -> Pos2 {
        Pos2::new(
            (self.origin[0] + normalized[0] * self.size) as f32,
            (self.origin[1] + normalized[1] * self.size) as f32,
        )
    }

    pub(crate) fn normalized(self, position: Pos2) -> [f64; 2] {
        [
            (f64::from(position.x) - self.origin[0]) / self.size,
            (f64::from(position.y) - self.origin[1]) / self.size,
        ]
    }

    pub(crate) fn position(self, coordinate: MapCoordinate) -> Pos2 {
        Pos2::new(
            (self.origin[0] + normalized_x(coordinate.longitude) * self.size) as f32,
            (self.origin[1] + normalized_y(coordinate.latitude) * self.size) as f32,
        )
    }

    pub(crate) fn coordinate(self, position: Pos2) -> MapCoordinate {
        MapCoordinate::new(
            longitude_from_normalized((f64::from(position.x) - self.origin[0]) / self.size),
            latitude_from_normalized((f64::from(position.y) - self.origin[1]) / self.size),
        )
    }

    pub(crate) fn region_rect(self, region: MapRegion) -> Rect {
        Rect::from_min_max(
            self.position(MapCoordinate::new(region.west, region.north)),
            self.position(MapCoordinate::new(region.east, region.south)),
        )
    }

    pub(crate) fn region(self, rect: Rect) -> MapRegion {
        let top_left = self.coordinate(rect.min);
        let bottom_right = self.coordinate(rect.max);
        MapRegion::new(
            top_left.longitude,
            bottom_right.latitude,
            bottom_right.longitude,
            top_left.latitude,
        )
    }
}

struct NormalizedRect {
    min: [f64; 2],
    max: [f64; 2],
}

impl NormalizedRect {
    fn width(&self) -> f64 {
        (self.max[0] - self.min[0]).max(f64::EPSILON)
    }

    fn height(&self) -> f64 {
        (self.max[1] - self.min[1]).max(f64::EPSILON)
    }

    fn center(&self) -> [f64; 2] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
        ]
    }
}

fn normalized_rect(region: MapRegion) -> NormalizedRect {
    NormalizedRect {
        min: [normalized_x(region.west), normalized_y(region.north)],
        max: [normalized_x(region.east), normalized_y(region.south)],
    }
}

pub(crate) fn region_aspect_ratio(region: MapRegion) -> f32 {
    let normalized = normalized_rect(region);
    (normalized.width() / normalized.height()) as f32
}

fn normalized_x(longitude: f64) -> f64 {
    (longitude.clamp(-180.0, 180.0) + 180.0) / 360.0
}

fn longitude_from_normalized(x: f64) -> f64 {
    (x * 360.0 - 180.0).clamp(-180.0, 180.0)
}

fn normalized_y(latitude: f64) -> f64 {
    let latitude = latitude.clamp(-MAX_LATITUDE, MAX_LATITUDE).to_radians();
    (1.0 - (latitude.tan() + 1.0 / latitude.cos()).ln() / PI) * 0.5
}

fn latitude_from_normalized(y: f64) -> f64 {
    let projected = PI * (1.0 - 2.0 * y);
    projected
        .sinh()
        .atan()
        .to_degrees()
        .clamp(-MAX_LATITUDE, MAX_LATITUDE)
}
