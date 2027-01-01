use super::*;
use crate::reactive::*;
use crate::styled::{ColorRole, Frame, List, Size, Space, Theme, ThemeProvider};
use beui_components_styled::state_shade::StateShade;

const FILL: f32 = 60.0;
const INK: f32 = 11.0;

/// The fill of a frame, whether it is outlined and what a piece in the colour of text on it is
/// drawn in, with each of `fills` in turn.
fn drawn(theme: Theme, fills: &[ColorRole]) -> Vec<(Color32, bool, Color32)> {
    let _root = crate::reactive::RootScope::new();
    let fill = create_signal(ColorRole::Surface);
    let (document, [_shown]) = toolbar_of(move || {
        [view! {
            <ThemeProvider theme>
                <Frame width={Size::Custom(FILL)} fill={fill}>
                    <List align=Align::Start spacing=Space::None>
                        <Frame
                            width={Size::Custom(INK)}
                            height={Size::Custom(INK)}
                            fill=ColorRole::Text
                        />
                    </List>
                </Frame>
            </ThemeProvider>
        }]
    });
    let mut harness = Harness::new(document);
    let mut each = |role: ColorRole| {
        fill.set(role);
        let output = harness.frame(vec![]);
        let shapes = output.main().shapes();
        let filled = |width: f32| {
            shapes
                .iter()
                .find_map(|shape| match shape {
                    crate::native::Shape::Rect {
                        rect,
                        color,
                        stroke_width,
                        ..
                    } if rect.width() == width && *stroke_width == 0.0 => Some(*color),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("nothing {width} wide is filled"))
        };
        let outlined = shapes.iter().any(|shape| {
            matches!(shape, crate::native::Shape::Rect { stroke_width, .. } if *stroke_width > 0.0)
        });
        (filled(FILL), outlined, filled(INK))
    };
    fills.iter().map(|role| each(*role)).collect()
}

#[test]
fn what_lies_on_a_chosen_or_pressed_fill_turns_on_e_paper_alone() {
    let (white, black) = (Color32::WHITE, Color32::BLACK);
    let chosen = [
        ColorRole::Picked,
        ColorRole::State(StateShade::PickedHover),
        ColorRole::State(StateShade::Pressed),
    ];
    for (fill, _, ink) in drawn(Theme::EPAPER, &chosen) {
        assert_eq!((fill, ink), (black, white));
    }
    let marked = [
        ColorRole::State(StateShade::Hover),
        ColorRole::AccentSoft,
        ColorRole::DangerSoft,
        ColorRole::Track,
        ColorRole::Control,
    ];
    for (role, drawn) in marked.iter().zip(drawn(Theme::EPAPER, &marked)) {
        assert_eq!(
            drawn,
            (white, true, black),
            "{role:?} is outlined, not grey"
        );
    }
    assert_eq!(
        drawn(
            Theme::EPAPER,
            &[ColorRole::Picked, ColorRole::Surface, ColorRole::Shade]
        )[1..],
        [(white, false, black), (white, false, black)],
        "what is no longer chosen is as it was"
    );
    for theme in [Theme::LIGHT, Theme::DARK, Theme::OLED] {
        for (_, outlined, ink) in drawn(theme, &[&chosen[..], &marked[..]].concat()) {
            assert_eq!((outlined, ink), (false, theme.text), "{:?}", theme.kind);
        }
    }
}
