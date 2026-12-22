use std::f32::consts::TAU;
use std::rc::Rc;

use beui_components_styled::{Border, ColorRole, Frame, Icon, Radius, Text, TextSize};
use beui_core::drawn_cursor;
use beui_types::{Color32, CursorIcon, Pos2, Vec2, vec2};
use beui_view::native_api::core_painter;
use beui_view::primitives::{Canvas, CanvasItem, Drawing};
use beui_view::reactive::*;
use beui_view::types::Align2;
use beui_view::types::icons::{Glyph, ICON_ARROW_UP, ICON_MOUSE};

pub const COLOR: Color32 = Color32::WHITE;
pub const SIZE: Vec2 = Vec2::splat(drawn_cursor::EXTENT);
pub const HOTSPOT: Pos2 = Pos2::new(drawn_cursor::EXTENT / 2.0, drawn_cursor::EXTENT / 2.0);
pub const AWAY_INSET: f32 = 36.0;
pub const AWAY_STEPS: i32 = 90;
const MOUSE_SIZE: f32 = 32.0;
const ARROW_SIZE: f32 = 20.0;
const ARROW_OFFSET: f32 = 28.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Icon(CursorIcon),
    Away(i32),
}

impl Look {
    pub fn away(angle: f32) -> Self {
        let steps = (angle / TAU * AWAY_STEPS as f32).round() as i32;
        Self::Away(steps.rem_euclid(AWAY_STEPS))
    }

    pub fn angle(steps: i32) -> f32 {
        steps as f32 / AWAY_STEPS as f32 * TAU
    }
}

/// The cursor, its hotspot at `HOTSPOT`, or a mouse with an arrow to where it is away.
#[component]
pub fn Cursor(look: ReadSignal<Look>) -> NodeId {
    let icon = move || match look.get() {
        Look::Icon(icon) => Some(icon),
        Look::Away(_) => None,
    };
    let away = move || match look.get() {
        Look::Icon(_) => None,
        Look::Away(steps) => Some(Look::angle(steps)),
    };
    view! {
        <Canvas>
            <Show value={icon}>|icon: ReadSignal<CursorIcon>|
                <CanvasItem width={SIZE.x} height={SIZE.y}>
                    <Drawing
                        draw={move || -> Draw {
                            let icon = icon.get();
                            Rc::new(move |painter, _| {
                                drawn_cursor::paint(core_painter(painter), HOTSPOT, icon, COLOR);
                            })
                        }}
                    />
                </CanvasItem>
            </Show>
            <Show value={away}>|angle: ReadSignal<f32>|
                <CanvasItem width={SIZE.x} height={SIZE.y}>
                    <Frame rotate={angle}>
                        <Canvas>
                            <Badge
                                at={HOTSPOT - vec2(0.0, ARROW_OFFSET)}
                                across=ARROW_SIZE
                                glyph=ICON_ARROW_UP
                                size=TextSize::Sm
                            />
                        </Canvas>
                    </Frame>
                </CanvasItem>
                <Badge at=HOTSPOT across=MOUSE_SIZE glyph=ICON_MOUSE size=TextSize::Lg />
            </Show>
        </Canvas>
    }
}

/// An icon on a round ground of its own, which shows it over anything.
#[component]
fn Badge(at: Pos2, across: f32, glyph: Glyph, size: TextSize) -> CanvasItem {
    view! {
        <CanvasItem
            x={at.x - across / 2.0}
            y={at.y - across / 2.0}
            width={across}
            height={across}
        >
            <Frame
                fill=ColorRole::Surface
                border=Border::DEFAULT
                radius=Radius::Full
                align=Align2::CENTER
            >
                <Text size>
                    <Icon glyph={Some(glyph)} />
                </Text>
            </Frame>
        </CanvasItem>
    }
}
