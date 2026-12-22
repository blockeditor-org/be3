use std::time::{Duration, Instant};

use be_sdk_beui::MediaLevel;
use be_sdk_beui::beui::canvas::Overlay;
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{LayerLevel, NodeId, OverlayAnchor, Placement, Rect, TextAlign, vec2};
use beui::accesskit::{Live, Node, Role};
use beui::{Align, Direction};

pub(crate) const OSD_DURATION: Duration = Duration::from_millis(1500);

const FADE: Duration = Duration::from_millis(250);
/// How far up the area its foot is, as a share of the area's height.
const RAISED: f32 = 0.15;
const PADDING: Padding = Padding::symmetric(Space::Xl2, Space::Xl);
const BAR_WIDTH: Size = Size::Menu;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    pub glyph: Glyph,
    pub label: String,
    /// The level, 1 being full; without one the label shows in the bar's place, saying why.
    pub value: Option<f32>,
    pub muted: bool,
}

/// The volume, brightness or other level a key just changed, over the foot of `area` for a
/// moment each time `shown` fires. Presses go through it to what is beneath. The first display's
/// says the level to a screen reader.
#[component]
pub(crate) fn LevelOsd(
    level: Memo<Level>,
    shown: Trigger,
    area: Memo<Rect>,
    display: u32,
) -> NodeId {
    let since = StoredCell::new(None::<Instant>);
    let opacity = create_signal(0.0_f32);
    let step = move |at: Instant| {
        let Some(started) = since.get() else {
            return false;
        };
        let progress = tween(
            at.saturating_duration_since(started)
                .saturating_sub(OSD_DURATION)
                .as_secs_f32(),
            FADE.as_secs_f32(),
            Easing::Linear,
        );
        opacity.set(1.0 - progress);
        progress < 1.0
    };
    let fade = create_animation(
        move |frame| step(frame.now),
        move || {
            since.set(None);
            opacity.set(0.0);
        },
    );
    let ticking = create_timer(move || {
        fade.start();
        if fade.running() && !step(now()) {
            fade.finish();
        }
        None
    });
    create_effect_on_change(
        move || shown.track(),
        move |_, _| {
            fade.stop();
            since.set(Some(now()));
            opacity.set(1.0);
            ticking.restart(OSD_DURATION);
        },
    );
    let open = create_memo(move || opacity.get() > 0.0);
    // The room is taken off the area, not put around the card: an overlay's whole content covers
    // the program windows under it.
    view! {
        <Overlay
            anchor={move || {
                let area = area.get();
                let foot = vec2(0.0, area.height() * RAISED);
                OverlayAnchor::Rect(Rect::from_min_max(area.min, area.max - foot))
            }}
            placement=Placement::InsideBottom
            policy=LayerPolicy::Inert
            level=LayerLevel::Top
            contains_focus=false
            open={open}
        >||
            <Frame
                opacity={opacity}
                fill=ColorRole::Surface
                border={Border::DEFAULT}
                radius=Radius::Lg
                padding=PADDING
                @test_id={format!("desktop.osd.{display}")}
            >
                <LevelFace level spoken={display == 0} />
            </Frame>
        </Overlay>
    }
}

#[component]
fn LevelFace(level: Memo<Level>, spoken: bool) -> NodeId {
    let muted = create_memo(move || level.with(|level| level.muted));
    let value = create_memo(move || level.with(|level| level.value));
    let label = create_memo(move || level.with(|level| level.label.clone()));
    let said = create_memo(move || {
        let label = label.get();
        match (value.get(), muted.get()) {
            (Some(_), true) => format!("{label} muted"),
            (Some(value), false) => format!("{label} {}%", (value * 100.0).round()),
            (None, _) => label,
        }
    });
    if spoken {
        component_accessibility(create_memo(move || {
            let mut node = Node::new(Role::Status);
            node.set_live(Live::Polite);
            node.set_label(said.get());
            node
        }));
    }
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
                    most={MediaLevel::LOUDEST}
                />
            </Show>
        </List>
    }
}
