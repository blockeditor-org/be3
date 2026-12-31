//! What is drawn for the entities in the window that have no nodes: too many or too small, or
//! waiting for their turn to be built. A stand-in is the entity's box, ellipse or line in its own
//! colours, and one `CanvasItem` draws all that follow one another.

use std::rc::Rc;

use be_sdk_beui::beui::canvas::{CanvasItem, Drawing};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::use_theme;
use be_sdk_beui::beui::{Color32, FillRule, Path, Pos2, Rect, Vec2, pos2, reactive::Painter};
use be_type_infinite_canvas::{CanvasColor, CanvasEntity, CanvasFill, CanvasShape};
use uuid::Uuid;

use super::canvas::palette;
use super::paint::{PLACEHOLDER, Palette, drawn_bounds, frame_fill, resolve_color, with_opacity};
use super::state::CanvasState;
use crate::geometry::{WorldRect, entity_bounds, point};

/// The most points a line's stand-in goes through.
const LINE_POINTS: usize = 8;

#[derive(PartialEq)]
enum Look {
    Box {
        radius: f32,
    },
    Diamond,
    Line(Box<[Pos2]>),
    Text,
    Frame,
    /// A block's card or picture, in the colour of its thumbhash.
    Block(Option<Uuid>),
}

#[derive(PartialEq)]
pub(crate) struct StandIn {
    look: Look,
    /// Its box, before it is turned.
    rect: Rect,
    rotation: f32,
    fill: Option<CanvasColor>,
    stroke: CanvasColor,
    width: f32,
    opacity: f32,
    drawn: WorldRect,
}

impl StandIn {
    /// None for an entity that draws nothing of its own.
    pub(crate) fn of(entity: &CanvasEntity) -> Option<Self> {
        if entity.is_hidden() {
            return None;
        }
        let style = entity.style;
        let size = Vec2::new(entity.transform().size.x, entity.transform().size.y);
        let center = pos2(entity.transform().center.x, entity.transform().center.y);
        let mut rect = Rect::from_center_size(center, size);
        let mut rotation = entity.transform().rotation;
        let look = match entity.shape {
            CanvasShape::Rectangle => Look::Box {
                radius: style.corner_radius,
            },
            CanvasShape::Ellipse => Look::Box {
                radius: size.x.min(size.y) / 2.0,
            },
            CanvasShape::Diamond => Look::Diamond,
            CanvasShape::Path | CanvasShape::Freehand => {
                let points = match entity.shape {
                    CanvasShape::Freehand => {
                        entity.world_stroke().iter().map(|at| at.at()).collect()
                    }
                    _ => entity
                        .world_points()
                        .iter()
                        .map(|at| at.at())
                        .collect::<Vec<_>>(),
                };
                let last = points.len().checked_sub(1)?;
                let step = last.div_ceil(LINE_POINTS - 1).max(1);
                let kept = (0..last).step_by(step).chain([last]);
                Look::Line(kept.map(|index| point(points[index])).collect())
            }
            CanvasShape::Text => Look::Text,
            CanvasShape::Image | CanvasShape::Block => Look::Block(entity.block),
            CanvasShape::Editor => {
                rect = entity_bounds(entity).rect();
                rotation = 0.0;
                Look::Block(entity.block)
            }
            // A raster not decoded yet is drawn by nothing: it may be empty where others show.
            CanvasShape::Raster | CanvasShape::Group => return None,
            CanvasShape::Frame => {
                rect = entity_bounds(entity).rect();
                Look::Frame
            }
        };
        Some(Self {
            look,
            rect,
            rotation,
            fill: (style.fill != CanvasFill::None).then_some(style.fill_color),
            stroke: style.stroke_color,
            width: style.stroke_width.max(0.0),
            opacity: style.opacity.clamp(0.0, 1.0),
            drawn: drawn_bounds(entity),
        })
    }

    fn draw(&self, painter: &Painter, palette: &Palette, block: Option<Color32>) {
        let auto = palette.auto;
        let stroke = with_opacity(resolve_color(self.stroke, auto), self.opacity);
        let fill = self
            .fill
            .map(|fill| with_opacity(resolve_color(fill, auto), self.opacity));
        let turned;
        let painter = match self.rotation == 0.0 {
            true => painter,
            false => {
                turned = painter.rotated(self.rect.center(), self.rotation);
                &turned
            }
        };
        match &self.look {
            Look::Box { radius } => {
                if let Some(fill) = fill {
                    painter.rect_filled(self.rect, *radius, fill);
                }
                if self.width > 0.0 {
                    let half = self.width / 2.0;
                    painter.rect_stroke(self.rect.expand(half), radius + half, self.width, stroke);
                }
            }
            Look::Diamond => {
                let center = self.rect.center();
                let corners = [
                    pos2(center.x, self.rect.top()),
                    pos2(self.rect.right(), center.y),
                    pos2(center.x, self.rect.bottom()),
                    pos2(self.rect.left(), center.y),
                ];
                if let Some(fill) = fill {
                    painter.fill_path(&Path::polygon(corners), FillRule::NonZero, fill);
                }
                for side in 0..4 {
                    painter.line(corners[side], corners[(side + 1) % 4], self.width, stroke);
                }
            }
            Look::Line(points) => {
                // Its points are the world's, turned already.
                if let [point] = **points {
                    let dot = Rect::from_center_size(point, Vec2::splat(self.width));
                    painter.rect_filled(dot, self.width / 2.0, stroke);
                }
                for pair in points.windows(2) {
                    painter.line(pair[0], pair[1], self.width, stroke);
                }
            }
            Look::Text => {
                let line = Rect::from_center_size(
                    self.rect.center(),
                    Vec2::new(self.rect.width(), self.rect.height() * 0.5),
                );
                painter.rect_filled(line, 0.0, with_opacity(stroke, 0.4));
            }
            Look::Frame => {
                let fill = frame_fill(self.fill, palette);
                painter.rect_filled(self.rect, 0.0, fill);
            }
            Look::Block(_) => {
                let color = block.unwrap_or(PLACEHOLDER);
                painter.rect_filled(self.rect, 0.0, with_opacity(color, self.opacity));
            }
        }
    }
}

#[component]
pub(crate) fn StandIns(state: CanvasState, of: Memo<Vec<Rc<StandIn>>>) -> CanvasItem {
    let bounds = create_memo(move || {
        of.with(|of| {
            let drawn = of.iter().map(|stand_in| stand_in.drawn);
            drawn
                .reduce(WorldRect::union)
                .map_or(Rect::ZERO, |drawn| drawn.rect())
        })
    });
    let theme = use_theme();
    let draw = create_memo(move || {
        let (of, corner) = (of.get(), bounds.get().min.to_vec2());
        let palette = palette(&theme);
        let blocks: Vec<Option<Color32>> = of
            .iter()
            .map(|stand_in| match stand_in.look {
                Look::Block(block) => state.thumbhash_of(block?)?.average(),
                _ => None,
            })
            .collect();
        Drawn(Rc::new(move |painter: &Painter, _rect| {
            let painter = painter.transformed(-corner, 1.0);
            for (stand_in, block) in of.iter().zip(&blocks) {
                stand_in.draw(&painter, &palette, *block);
            }
        }))
    });
    view! {
        <CanvasItem
            x={move || bounds.get().left()}
            y={move || bounds.get().top()}
            width={move || bounds.get().width().max(1.0)}
            height={move || bounds.get().height().max(1.0)}
            scales=true
            pointer=false
        >
            <Drawing draw={move || draw.get().0} />
        </CanvasItem>
    }
}

/// A drawing, equal only to itself.
#[derive(Clone)]
struct Drawn(Draw);

impl PartialEq for Drawn {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
