use be_sdk_beui::beui::canvas::{CanvasItem, Drawing};
use std::rc::Rc;

use be_sdk_beui::beui::icons::ICON_GRID_3X3;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, Pos2, Rect, Vec2, pos2, reactive::Painter};
use be_type_infinite_canvas::{CanvasGrid, CanvasGridSpacing};

use super::paint::with_opacity;
use super::state::CanvasState;

const DOT_RADIUS: f32 = 1.0;
const FADED_GAP: f32 = 8.0;
const FULL_GAP: f32 = 12.0;
const TILE_DOTS: i32 = 32;
const ZOOM_STEPS: f32 = 4.0;
const MOST_TILES: i64 = 400;

#[derive(Clone)]
pub(crate) struct GridActions {
    pub(crate) shown: Action,
    pub(crate) small: Action,
    pub(crate) medium: Action,
    pub(crate) large: Action,
}

pub(crate) fn grid_actions(state: CanvasState) -> GridActions {
    let grid = state.grid();
    let live = !state.previewing();
    let toggle = Action::new("canvas.grid", "Show grid", move || {
        let grid = grid.get_untracked();
        state.set_grid(CanvasGrid {
            hidden: !grid.hidden,
            ..grid
        });
    })
    .glyph(ICON_GRID_3X3)
    .checked(move || !grid.get().hidden)
    .enabled(live)
    .register();
    let spaced = |id: &str, label: &'static str, spacing: CanvasGridSpacing| {
        Action::new(id, label, move || {
            state.set_grid(CanvasGrid {
                hidden: false,
                spacing,
            })
        })
        .radio(create_memo(move || grid.get().shown() == Some(spacing)))
        .enabled(live)
        .register()
    };
    GridActions {
        shown: toggle,
        small: spaced("canvas.grid-small", "Small grid", CanvasGridSpacing::Small),
        medium: spaced(
            "canvas.grid-medium",
            "Medium grid",
            CanvasGridSpacing::Medium,
        ),
        large: spaced("canvas.grid-large", "Large grid", CanvasGridSpacing::Large),
    }
}

pub(crate) fn world_spacing(spacing: CanvasGridSpacing) -> f32 {
    match spacing {
        CanvasGridSpacing::Small => 12.0,
        CanvasGridSpacing::Medium => 24.0,
        CanvasGridSpacing::Large => 48.0,
    }
}

/// About `scale`, in steps: what is to keep its size on screen is drawn again as this changes, not in
/// each frame of a zoom.
pub(crate) fn zoom_step(scale: f32) -> f32 {
    ((scale.log2() * ZOOM_STEPS).round() / ZOOM_STEPS).exp2()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GridLook {
    pub(crate) step: f32,
    pub(crate) radius: f32,
    pub(crate) between: f32,
    pub(crate) color: Color32,
}

impl GridLook {
    pub(crate) fn new(spacing: CanvasGridSpacing, scale: f32, color: Color32) -> Option<Self> {
        if !(scale.is_finite() && scale > 0.0) {
            return None;
        }
        let zoom = zoom_step(scale);
        let mut step = world_spacing(spacing);
        while step * zoom < FADED_GAP {
            step *= 2.0;
        }
        let between = ((step * zoom - FADED_GAP) / (FULL_GAP - FADED_GAP)).clamp(0.0, 1.0);
        Some(Self {
            step,
            radius: DOT_RADIUS / zoom,
            between,
            color,
        })
    }

    fn tile(self) -> f32 {
        self.step * TILE_DOTS as f32
    }

    pub(crate) fn tiles(self, visible: Rect) -> Vec<GridTile> {
        let size = self.tile();
        let span = |from: f32, to: f32| {
            let first = (from / size).floor();
            let last = (to / size).floor();
            (first.is_finite() && last.is_finite()).then_some((first as i64, last as i64))
        };
        let (Some((left, right)), Some((top, bottom))) = (
            span(visible.min.x, visible.max.x),
            span(visible.min.y, visible.max.y),
        ) else {
            return Vec::new();
        };
        if (right - left + 1) * (bottom - top + 1) > MOST_TILES {
            return Vec::new();
        }
        let step = self.step.to_bits();
        (top..=bottom)
            .flat_map(|y| (left..=right).map(move |x| GridTile { step, x, y }))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) struct GridTile {
    step: u32,
    x: i64,
    y: i64,
}

impl GridTile {
    fn rect(self) -> Rect {
        let size = f32::from_bits(self.step) * TILE_DOTS as f32;
        Rect::from_min_size(
            pos2(self.x as f32 * size, self.y as f32 * size),
            Vec2::splat(size),
        )
    }
}

/// Draws the dots of a tile whose first is at `corner`, those `inside` alone if that is given.
fn draw_tile(painter: &Painter, corner: Pos2, look: GridLook, inside: Option<Rect>) {
    let between = with_opacity(look.color, look.between);
    let size = Vec2::splat(look.radius * 2.0);
    for row in 0..TILE_DOTS {
        for column in 0..TILE_DOTS {
            let offset = Vec2::new(column as f32, row as f32) * look.step;
            let center = corner + offset;
            if inside.is_some_and(|inside| !inside.contains(center)) {
                continue;
            }
            let color = match row % 2 == 0 && column % 2 == 0 {
                true => look.color,
                false => between,
            };
            painter.rect_filled(Rect::from_center_size(center, size), look.radius, color);
        }
    }
}

/// One of the squares a grid is drawn in, of the canvas itself or of the frame that is `within` its
/// own corner and its size.
#[component]
pub(crate) fn GridTileItem(
    tile: GridTile,
    look: Memo<Option<GridLook>>,
    within: Option<Memo<Vec2>>,
) -> CanvasItem {
    let rect = tile.rect();
    let step = f32::from_bits(tile.step);
    // None where all of its dots are, so that only those at the frame's edges follow its size.
    let inside = create_memo(move || {
        let size = within?.get();
        let dots = Rect::from_min_size(Pos2::ZERO, size).shrink(DOT_RADIUS);
        (!dots.contains_rect(rect)).then(|| dots.translate(-rect.min.to_vec2()))
    });
    let draw = create_signal::<Draw>(Rc::new(|_, _| {}));
    create_effect(move || {
        let Some(look) = look.get().filter(|look| look.step == step) else {
            return;
        };
        let inside = inside.get();
        draw.set_unconditionally(Rc::new(move |painter: &Painter, rect: Rect| {
            let inside = inside.map(|inside| inside.translate(rect.min.to_vec2()));
            draw_tile(painter, rect.min, look, inside)
        }));
    });
    view! {
        <CanvasItem
            x={rect.left()}
            y={rect.top()}
            width={rect.width()}
            height={rect.height()}
            clip=false
            pointer=false
            scales=true
        >
            <Drawing draw={draw} />
        </CanvasItem>
    }
}
