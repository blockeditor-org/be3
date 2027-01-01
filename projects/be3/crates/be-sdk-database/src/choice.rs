use be_sdk_beui::be_block_content::{Misread, unread};
use be_type_database::database_schema::{
    ChoiceColor, ChoiceIcon, ChoiceStage, DatabaseEnumOption,
};
use std::rc::Rc;

use beui::styled::Stroke as StrokeWidth;
use beui::{Align, Painter, Path, Rect, TextAlign, pos2, vec2};
use beui::icons::Glyph;
use beui::icons::{
    ICON_CIRCLE, ICON_CIRCLE_CHECK, ICON_CIRCLE_DASHED, ICON_CIRCLE_DOT_DASHED,
    ICON_CIRCLE_ELLIPSIS, ICON_CIRCLE_X, ICON_FLAG, ICON_OCTAGON_ALERT, ICON_SIGNAL_HIGH,
    ICON_SIGNAL_LOW, ICON_SIGNAL_MEDIUM, ICON_STAR,
};
use beui::reactive::*;
use beui::styled::theme::ThemeKind;
use beui::styled::*;
use beui::{Color, Color32, ColorDefinitions, ColorVar, NodeId, SchemeColors};

pub fn choice_glyph(icon: &ChoiceIcon) -> Option<Glyph> {
    Some(match icon {
        ChoiceIcon::None | ChoiceIcon::Later(_) => return None,
        ChoiceIcon::Backlog => ICON_CIRCLE_ELLIPSIS,
        ChoiceIcon::Todo => ICON_CIRCLE,
        ChoiceIcon::Started => ICON_CIRCLE_DOT_DASHED,
        ChoiceIcon::Review => ICON_CIRCLE_DASHED,
        ChoiceIcon::Done => ICON_CIRCLE_CHECK,
        ChoiceIcon::Canceled => ICON_CIRCLE_X,
        ChoiceIcon::Low => ICON_SIGNAL_LOW,
        ChoiceIcon::Medium => ICON_SIGNAL_MEDIUM,
        ChoiceIcon::High => ICON_SIGNAL_HIGH,
        ChoiceIcon::Urgent => ICON_OCTAGON_ALERT,
        ChoiceIcon::Flag => ICON_FLAG,
        ChoiceIcon::Star => ICON_STAR,
    })
}

pub fn choice_icon_label(icon: &ChoiceIcon) -> &'static str {
    match icon {
        ChoiceIcon::None => "No icon",
        ChoiceIcon::Backlog => "Backlog",
        ChoiceIcon::Todo => "To do",
        ChoiceIcon::Started => "Started",
        ChoiceIcon::Review => "In review",
        ChoiceIcon::Done => "Done",
        ChoiceIcon::Canceled => "Canceled",
        ChoiceIcon::Low => "Low",
        ChoiceIcon::Medium => "Medium",
        ChoiceIcon::High => "High",
        ChoiceIcon::Urgent => "Urgent",
        ChoiceIcon::Flag => "Flag",
        ChoiceIcon::Star => "Star",
        ChoiceIcon::Later(_) => unread(Misread::Newer),
    }
}

pub fn choice_color_label(color: &ChoiceColor) -> &'static str {
    match color {
        ChoiceColor::Gray => "Gray",
        ChoiceColor::Blue => "Blue",
        ChoiceColor::Teal => "Teal",
        ChoiceColor::Green => "Green",
        ChoiceColor::Yellow => "Yellow",
        ChoiceColor::Orange => "Orange",
        ChoiceColor::Red => "Red",
        ChoiceColor::Pink => "Pink",
        ChoiceColor::Purple => "Purple",
        ChoiceColor::Later(_) => unread(Misread::Newer),
    }
}

beui::color_var!(GRAY, BLUE, TEAL, GREEN, YELLOW, ORANGE, RED, PINK, PURPLE);

fn choice_var(color: &ChoiceColor) -> ColorVar {
    match color {
        ChoiceColor::Gray | ChoiceColor::Later(_) => GRAY,
        ChoiceColor::Blue => BLUE,
        ChoiceColor::Teal => TEAL,
        ChoiceColor::Green => GREEN,
        ChoiceColor::Yellow => YELLOW,
        ChoiceColor::Orange => ORANGE,
        ChoiceColor::Red => RED,
        ChoiceColor::Pink => PINK,
        ChoiceColor::Purple => PURPLE,
    }
}

fn choice_definitions(light: ThemeKind, dark: ThemeKind) -> ColorDefinitions {
    ChoiceColor::ALL
        .into_iter()
        .map(|color| {
            let colors =
                SchemeColors::new(choice_literal(&color, light), choice_literal(&color, dark));
            (choice_var(&color), colors)
        })
        .collect()
}

#[derive(Clone, Copy)]
pub struct ChoiceColors(ThemeStore);

pub fn use_choice_colors() -> ChoiceColors {
    define_themed_colors(choice_definitions);
    ChoiceColors(use_theme())
}

impl ChoiceColors {
    pub fn get(self, color: &ChoiceColor) -> Color {
        self.0
            .themed(choice_var(color), |kind| choice_literal(color, kind))
    }
}

fn choice_literal(color: &ChoiceColor, kind: ThemeKind) -> Color32 {
    let (dark, light) = match color {
        ChoiceColor::Gray | ChoiceColor::Later(_) => ((141, 153, 174), (96, 106, 124)),
        ChoiceColor::Blue => ((108, 140, 255), (37, 99, 235)),
        ChoiceColor::Teal => ((78, 196, 196), (13, 130, 122)),
        ChoiceColor::Green => ((63, 182, 139), (22, 128, 74)),
        ChoiceColor::Yellow => ((229, 190, 70), (150, 110, 0)),
        ChoiceColor::Orange => ((236, 140, 72), (190, 86, 10)),
        ChoiceColor::Red => ((240, 112, 102), (196, 40, 40)),
        ChoiceColor::Pink => ((232, 122, 172), (186, 40, 118)),
        ChoiceColor::Purple => ((176, 122, 224), (118, 56, 226)),
    };
    let (red, green, blue) = match kind {
        ThemeKind::Dark | ThemeKind::OledDark => dark,
        ThemeKind::Light | ThemeKind::EPaper => light,
    };
    Color32::from_rgb(red, green, blue)
}

/// A ring as full as a row of `stage` is far: empty, half or whole, so that it is told without its
/// `color`.
#[component]
fn StageRing(stage: Memo<Option<ChoiceStage>>, color: Memo<Color>) -> NodeId {
    let draw = Prop::dynamic(move || {
        let (stage, color) = (stage.get(), color.get());
        Rc::new(move |painter: &Painter, rect: Rect| {
            let width = RING_WIDTH.px();
            let center = rect.center();
            let radius = rect.width().min(rect.height()) * RING_RADIUS;
            let circle = |radius: f32| Path::ellipse(center, vec2(radius, radius));
            let filled = match stage {
                None | Some(ChoiceStage::First) => None,
                Some(ChoiceStage::Between) => Some(right_half(center, radius - width * 1.5)),
                Some(ChoiceStage::Closed) => Some(circle(radius)),
            };
            painter.stroke_path(
                &circle(radius - width * 0.5),
                &beui::Stroke::new(width),
                color,
            );
            if let Some(filled) = filled {
                painter.fill_path(&filled, FillRule::NonZero, color);
            }
        }) as Draw
    });
    view! {
        <Drawing draw />
    }
}

const RING_WIDTH: StrokeWidth = StrokeWidth::Focus;
/// Of the side of what the ring is drawn in, as far as the circles of the icons beside it reach.
const RING_RADIUS: f32 = 0.45;

fn right_half(center: Pos2, radius: f32) -> Path {
    // How far along its tangent the control point of a quarter of a circle lies.
    let handle = radius * 0.552_285;
    Path::new()
        .move_to(pos2(center.x, center.y - radius))
        .cubic_to(
            pos2(center.x + handle, center.y - radius),
            pos2(center.x + radius, center.y - handle),
            pos2(center.x + radius, center.y),
        )
        .cubic_to(
            pos2(center.x + radius, center.y + handle),
            pos2(center.x + handle, center.y + radius),
            pos2(center.x, center.y + radius),
        )
        .close()
}

/// What stands for a choice: how far it says a row is (`DatabaseEnumOption::stage`), else its icon,
/// else a dot, in its colour. With no choice it is a broken ring.
#[component]
pub fn ChoiceMark(
    option: Prop<Option<DatabaseEnumOption>>,
    #[prop(default = TextSize::Body)] size: TextSize,
) -> NodeId {
    let colors = use_choice_colors();
    let option = option.memo();
    let dot_color = create_memo(move || {
        option.with(|option| match option {
            Some(option) => ColorRole::Custom(colors.get(&option.color)),
            None => ColorRole::TextMuted,
        })
    });
    let color = create_memo(move || {
        option.with(|option| match option {
            Some(option) => TextColor::Custom(colors.get(&option.color)),
            None => TextColor::Muted,
        })
    });
    let glyph = create_memo(move || {
        option.with(|option| match option {
            Some(option) => choice_glyph(&option.icon),
            None => Some(ICON_CIRCLE_DASHED),
        })
    });
    let stage = create_memo(move || option.with(|option| option.as_ref()?.stage));
    let ring_color = create_memo(move || {
        let color = option.with(|option| option.as_ref().map(|option| option.color.clone()));
        colors.get(&color.unwrap_or_default())
    });
    let shape = create_memo(move || match (stage.get(), glyph.get()) {
        (Some(_), _) => Shape::Ring,
        (None, Some(_)) => Shape::Icon,
        (None, None) => Shape::Dot,
    });
    let mark = use_icon_size(size);
    let dot = create_memo(move || Size::Custom(mark.get().px() * 0.5));
    view! {
        <Frame width=mark height=mark>
            <Dynamic value={shape}>|shape: Shape| {
                match shape {
                    Shape::Ring => view! {
                        <StageRing stage={stage} color={ring_color} />
                    },
                    Shape::Icon => view! {
                        <Text size color={color} align=TextAlign::Center>
                            <Icon glyph={glyph} />
                        </Text>
                    },
                    Shape::Dot => view! {
                        <Frame align=Align::Center>
                            <Frame width=dot height=dot radius=Radius::Full fill={dot_color} />
                        </Frame>
                    },
                }
            }</Dynamic>
        </Frame>
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Ring,
    Icon,
    Dot,
}

/// A choice as its name, tinted in its colour, after its icon where it has one.
#[component]
pub fn ChoiceChip(option: Prop<Option<DatabaseEnumOption>>) -> NodeId {
    let colors = use_choice_colors();
    let option = option.memo();
    let name = create_memo(move || {
        option.with(|option| option.as_ref().map(|option| option.name.clone()))
            .unwrap_or_default()
    });
    let color = create_memo(move || {
        option.with(|option| option.as_ref().map(|option| colors.get(&option.color)))
    });
    let iconic = create_memo(move || {
        option.with(|option| choice_glyph(&option.as_ref()?.icon)).is_some()
    });
    view! {
        <Chip label={name} color={color}>
            <Show value={iconic}>
                <ChoiceMark option={option} size=TextSize::Small />
            </Show>
        </Chip>
    }
}
