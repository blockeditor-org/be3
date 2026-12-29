use beui_types::{Corners, Pos2, Rect, Rotation, Vec2};

/// A rect with round corners, turned or not, that clips what is in it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Round {
    pub rect: Rect,
    pub corners: Corners,
    pub rotation: Rotation,
}

impl Round {
    pub fn bounds(self) -> Rect {
        self.rotation.bounds(self.rect)
    }

    pub fn translate(self, by: Vec2) -> Self {
        Self {
            rect: self.rect.translate(by),
            rotation: self.rotation.translate(by),
            ..self
        }
    }

    /// Scaled by `factor`, and then moved by `origin`.
    pub fn scaled(self, factor: f32, origin: Vec2) -> Self {
        Self {
            rect: self.rect.scaled(factor),
            corners: self.corners.scaled(factor),
            rotation: self.rotation.scaled(factor),
        }
        .translate(origin)
    }

    /// Where in its bounds it leaves something out.
    pub fn cuts(self) -> Vec<Rect> {
        if self.rotation.turns() {
            return vec![self.bounds()];
        }
        let Rect { min, max } = self.rect;
        let Corners {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        } = self.corners;
        [
            (min, top_left, Vec2::new(1.0, 1.0)),
            (Pos2::new(max.x, min.y), top_right, Vec2::new(-1.0, 1.0)),
            (max, bottom_right, Vec2::new(-1.0, -1.0)),
            (Pos2::new(min.x, max.y), bottom_left, Vec2::new(1.0, -1.0)),
        ]
        .into_iter()
        .filter(|(_, radius, _)| *radius > 0.0)
        .map(|(corner, radius, inward)| {
            let inner = corner + inward * radius;
            Rect::from_min_max(
                Pos2::new(corner.x.min(inner.x), corner.y.min(inner.y)),
                Pos2::new(corner.x.max(inner.x), corner.y.max(inner.y)),
            )
        })
        .collect()
    }
}
