use super::*;
use crate::painter::Shape;
use crate::reactive::*;
use crate::styled::theme::Theme;
use crate::styled::*;

fn colors(theme: Theme, mark: fn() -> NodeId) -> Vec<Color32> {
    let document = build_node(move || {
        view! {
            <ThemeProvider theme>{mark()}</ThemeProvider>
        }
    });
    let output = Harness::new(document).frame(Vec::new());
    (output.main().shapes().iter())
        .filter_map(|shape| match shape {
            Shape::Rect { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn tick_box() -> NodeId {
    view! {
        <Checkbox checked={create_signal(false)} />
    }
}

fn radio_mark() -> NodeId {
    view! {
        <RadioGroup
            options={view! {
                <ChoiceItem value=1 label={String::new()} />
            }}
            selected={create_signal(None::<i32>)}
        />
    }
}

#[test]
fn an_empty_tick_box_and_radio_mark_are_seen_on_every_surface() {
    let _root = crate::reactive::RootScope::new();
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT, Theme::EPAPER] {
        for (name, mark) in [
            ("tick box", tick_box as fn() -> NodeId),
            ("radio mark", radio_mark),
        ] {
            let drawn = colors(theme, mark);
            for surface in [theme.background, theme.surface, theme.control] {
                assert!(
                    drawn.iter().any(|color| contrast(*color, surface) >= 3.0),
                    "a {name} on {surface:?} has a line that is seen: {drawn:?}"
                );
            }
        }
    }
}
