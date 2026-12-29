use be_sdk_beui::beui::canvas::CanvasItem;
use be_sdk_beui::beui::icons::ICON_MAP_PIN;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, Pos2, Rect, TextAlign};
use be_type_map::{MapColor, MapPoint};
use beui::Align;
use uuid::Uuid;

/// The text size its pin is an icon beside, whatever size other text is: what is on a map is where
/// it is for everyone.
const MARKER_SIZE: TextSize = TextSize::Custom(20.0);
const PIN_SIZE: f32 = MARKER_SIZE.px() * ICON_SCALE;
const RING_SIZE: f32 = PIN_SIZE + 6.0;
const LABEL_HEIGHT: f32 = 18.0;
const LABEL_WIDTH: f32 = 168.0;
const HIT_RADIUS: f32 = 14.0;
const DEFAULT_COLOR: Color32 = Color32::from_rgb(224, 49, 49);
const LABEL_BACKGROUND: Color32 = Color32::from_rgba_unmultiplied(255, 255, 255, 190);
const LABEL_COLOR: Color32 = Color32::from_gray(30);

pub(crate) const MARKER_HEIGHT: f32 = RING_SIZE + LABEL_HEIGHT;

pub(crate) fn marker_color(color: MapColor) -> Color32 {
    match color {
        MapColor::Default => DEFAULT_COLOR,
        MapColor::Rgb { red, green, blue } => Color32::from_rgb(red, green, blue),
    }
}

#[component]
pub(crate) fn Marker(
    tip: Prop<Pos2>,
    scale: Prop<f32>,
    color: Prop<Color32>,
    selected: Prop<bool>,
    label: Prop<String>,
) -> CanvasItem {
    let unit = create_memo(move || 1.0 / scale.get().max(f32::EPSILON));
    let x = create_memo(move || tip.get().x - LABEL_WIDTH / 2.0 * unit.get());
    let y = create_memo(move || tip.get().y - RING_SIZE * unit.get());
    let width = create_memo(move || LABEL_WIDTH * unit.get());
    let height = create_memo(move || MARKER_HEIGHT * unit.get());
    let named = create_memo({
        let label = label.clone();
        move || !label.with(String::is_empty)
    });
    view! {
        <CanvasItem x={x} y={y} width={width} height={height}>
            <List spacing=Space::None align=Align::Center>
                <Frame
                    width={Size::Custom(RING_SIZE)}
                    height={Size::Custom(RING_SIZE)}
                    radius=Radius::Full
                    border={move || selected.get().then_some(Border::new(ColorRole::Accent).width(Stroke::Focus))}
                >
                    <Text
                        size=MARKER_SIZE
                        color={color.map(|color| TextColor::Custom(color.into()))}
                        align=TextAlign::Center
                    >
                        <Icon glyph=ICON_MAP_PIN />
                    </Text>
                </Frame>
                <Show value={named}>|| {
                    let label = label.clone();
                    view! {
                        <Frame
                            fill={ColorRole::Custom(LABEL_BACKGROUND.into())}
                            radius=Radius::Xs
                            padding={Padding::horizontal(Space::Xs2)}
                            height={Size::Custom(LABEL_HEIGHT)}
                        >
                            <Text
                                style=TextStyle::CAPTION
                                align=TextAlign::Center
                                color={TextColor::Custom(LABEL_COLOR.into())}
                            >
                                {label}
                            </Text>
                        </Frame>
                    }
                }</Show>
            </List>
        </CanvasItem>
    }
}

pub(crate) fn point_at(
    points: &[MapPoint],
    tip: impl Fn(&MapPoint) -> Pos2,
    position: Pos2,
) -> Option<Uuid> {
    points
        .iter()
        .rev()
        .find(|point| {
            let tip = tip(point);
            marker_rect(tip).expand(2.0).contains(position)
                || (tip - position).length() <= HIT_RADIUS
        })
        .map(|point| point.id)
}

fn marker_rect(tip: Pos2) -> Rect {
    Rect::from_min_max(
        Pos2::new(
            tip.x - PIN_SIZE / 2.0,
            tip.y - PIN_SIZE,
        ),
        Pos2::new(tip.x + PIN_SIZE / 2.0, tip.y),
    )
}
