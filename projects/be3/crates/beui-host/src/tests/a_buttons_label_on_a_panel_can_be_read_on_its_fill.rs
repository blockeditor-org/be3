use be_lib_glass_look::NAME;
use styled::material::READABLE;

use super::*;
use crate::WindowId;
use crate::painter::Shape;
use crate::reactive::*;
use crate::styled::theme::Theme;
use crate::styled::{ButtonRole, Dialog, ThemeProvider};

/// The colours of what is written on glass are not for what lies on a fill of its own there.
#[test]
fn a_buttons_label_on_a_panel_can_be_read_on_its_fill() {
    for (glass, size) in [None, Some(NAME)]
        .into_iter()
        .flat_map(|glass| [(glass, vec2(1000.0, 700.0)), (glass, vec2(390.0, 700.0))])
    {
        let _root = RootScope::new();
        let document = build_node(move || {
            view! {
                <ThemeProvider theme=Theme::LIGHT>
                    <Dialog open=true title="A form" on_dismiss={|| ()}>
                        <styled::Button role=ButtonRole::Primary label="Save" />
                        <styled::Button role=ButtonRole::Destructive label="Delete" />
                    </Dialog>
                </ThemeProvider>
            }
        });
        let mut harness = Harness::sized(document, size);
        harness
            .context()
            .windows()
            .set_hosted_effect(WindowId::MAIN, glass);
        harness.settle();
        let shapes = harness.frame(Vec::new()).main().shapes();
        for label in ["Save", "Delete"] {
            let (at, written, ink) = (shapes.iter().enumerate())
                .find_map(|(at, shape)| match shape {
                    Shape::Text {
                        galley,
                        origin,
                        color,
                        ..
                    } if galley.text() == label => Some((at, *origin, *color)),
                    _ => None,
                })
                .expect("the button's label is drawn");
            let fill = (shapes[..at].iter().rev())
                .find_map(|shape| match shape {
                    Shape::Rect {
                        rect,
                        color,
                        stroke_width: 0.0,
                        ..
                    } if rect.contains(written) => Some(*color),
                    _ => None,
                })
                .expect("the button is filled");
            let ratio = contrast(ink, fill);
            assert!(
                ratio >= READABLE,
                "{label} at {size:?}, glass {glass:?}: {ratio} of {ink:?} on {fill:?}"
            );
        }
    }
}

fn contrast(one: Color32, other: Color32) -> f32 {
    let [one, other] = [one, other].map(|color| {
        let [red, green, blue, _] = color.to_array();
        let [red, green, blue] =
            [red, green, blue].map(|part| (f32::from(part) / 255.0).powf(2.2));
        0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05
    });
    one.max(other) / one.min(other)
}
