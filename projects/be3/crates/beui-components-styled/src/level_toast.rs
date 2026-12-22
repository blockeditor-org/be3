use std::time::Duration;

use beui_components_unstyled as unstyled;
use beui_view::reactive::*;
use beui_view::types::icons::Glyph;
use beui_view::types::{Align, Direction, Placement, Rect, TextAlign, vec2};

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::progress::Progress;
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::tokens::{Padding, Size, Space};

pub const LEVEL_TOAST_DURATION: Duration = Duration::from_millis(1500);

const FADE: Duration = Duration::from_millis(250);
/// How far up the area its foot is, as a share of the area's height.
const RAISED: f32 = 0.15;
const PADDING: Padding = Padding::symmetric(Space::Xl2, Space::Xl);
const BAR_WIDTH: Size = Size::Menu;

/// What a [`LevelToast`] shows: a level that a key or a dial changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub glyph: Glyph,
    pub label: String,
    /// The level, 1 being full; without one the label shows in the bar's place, saying why.
    pub value: Option<f32>,
    pub muted: bool,
}

/// The volume, brightness or other level a key just changed, over the foot of `area` for a
/// moment each time `shown` fires. Presses go through it to what is beneath.
#[component]
pub fn LevelToast(
    level: Prop<Level>,
    shown: Trigger,
    area: Prop<Rect>,
    /// The most the level goes to (`Progress`'s).
    #[prop(default = 1.0)]
    most: Prop<f32>,
    #[prop(default = String::new())] id: Prop<String>,
) -> NodeId {
    let level = create_memo(move || level.get());
    // The room is taken off the area, not put around the card: an overlay's whole content covers
    // the program windows under it.
    let anchor = area.map(|area| {
        let foot = vec2(0.0, area.height() * RAISED);
        OverlayAnchor::Rect(Rect::from_min_max(area.min, area.max - foot))
    });
    view! {
        <unstyled::BriefToast
            anchor
            placement=Placement::InsideBottom
            shown
            duration=LEVEL_TOAST_DURATION
            fade=FADE
        >|opacity: ReadSignal<f32>| {
            let id = id.clone();
            let most = most.clone();
            view! {
                <Frame
                    opacity={opacity}
                    fill=ColorRole::Surface
                    border={Border::DEFAULT}
                    radius=Radius::Lg
                    padding=PADDING
                    @test_id={id}
                >
                    <LevelFace level most />
                </Frame>
            }
        }</unstyled::BriefToast>
    }
}

#[component]
fn LevelFace(level: Memo<Level>, most: Prop<f32>) -> NodeId {
    let muted = create_memo(move || level.with(|level| level.muted));
    let value = create_memo(move || level.with(|level| level.value));
    let label = create_memo(move || level.with(|level| level.label.clone()));
    let said = create_memo(move || match value.get() {
        Some(value) if value > 1.0 => {
            format!("{} {}%", label.get(), (value * 100.0).round())
        }
        _ => label.get(),
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xl>
            <Text
                size=TextSize::Xl
                color={move || match muted.get() {
                    true => TextColor::Muted,
                    false => TextColor::Default,
                }}
                align=TextAlign::Center
            >
                <Icon glyph={move || Some(level.with(|level| level.glyph))} />
            </Text>
            <Show
                value={move || value.with(Option::is_some)}
                fallback={move || view! {
                    <Frame width=BAR_WIDTH>
                        <Text color=TextColor::Muted>{label}</Text>
                    </Frame>
                }}
            >
                <Progress
                    value={move || value.get().map(|value| value.max(0.0))}
                    label={said}
                    width=BAR_WIDTH
                    fill={move || match muted.get() {
                        true => ColorRole::TextMuted,
                        false => ColorRole::Accent,
                    }}
                    most
                />
            </Show>
        </List>
    }
}
