use super::*;
use crate::painter::Shape;
use crate::reactive::*;
use crate::styled::theme::Theme;
use crate::styled::*;

/// What is drawn of `mark` where it lies on `surface`, that first, at rest and under the pointer.
fn colors(theme: Theme, surface: ColorRole, mark: fn() -> NodeId) -> [Vec<Color32>; 2] {
    let document = build_node(move || {
        view! {
            <ThemeProvider theme>
                <styled::Frame fill=surface>{mark()}</styled::Frame>
            </ThemeProvider>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    [Vec::new(), vec![Input::PointerMoved(pos2(9.0, 9.0))]].map(|input| {
        harness.frame(input);
        let output = harness.frame(Vec::new());
        (output.main().shapes().iter())
            .filter_map(|shape| match shape {
                Shape::Rect { color, .. } => Some(*color),
                _ => None,
            })
            .collect()
    })
}

fn tick_box() -> NodeId {
    view! {
        <Checkbox checked={create_signal(false)} />
    }
}

fn tick_box_that_cant_be_changed() -> NodeId {
    view! {
        <Checkbox checked={create_signal(false)} disabled=true />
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
            (
                "tick box that can't be changed",
                tick_box_that_cant_be_changed,
            ),
            ("radio mark", radio_mark),
        ] {
            for surface in [
                ColorRole::Background,
                ColorRole::Surface,
                ColorRole::Control,
                ColorRole::Picked,
            ] {
                for drawn in colors(theme, surface, mark) {
                    assert!(
                        drawn.iter().any(|color| contrast(*color, drawn[0]) >= 3.0),
                        "a {name} on {surface:?} has a line that is seen: {drawn:?}"
                    );
                }
            }
        }
    }
}
