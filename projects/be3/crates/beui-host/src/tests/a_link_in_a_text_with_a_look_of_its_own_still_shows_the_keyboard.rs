use super::*;

/// The fill of a link under the keyboard, and the colour of its words on it, come before the
/// `color` and `background` it was given.
#[test]
fn a_link_in_a_text_with_a_look_of_its_own_still_shows_the_keyboard() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        view! {
            <styled::Text>
                "See "
                <styled::Span
                    color=styled::TextColor::Danger
                    background=styled::ColorRole::Shade
                    on_press={|| {}}
                >
                    "this"
                </styled::Span>
            </styled::Text>
        }
    });
    let mut harness = Harness::new(document);
    let theme = styled::Theme::DARK;
    let output = harness.frame(Vec::new());
    assert!(filled(&output, theme.shade) && !filled(&output, theme.accent_fill));
    harness.key(Key::Tab, Modifiers::NONE);
    let output = harness.frame(Vec::new());
    assert!(filled(&output, theme.accent_fill) && !filled(&output, theme.shade));
    assert!(
        filled(&output, theme.on_accent),
        "its underline is in the colour of its words"
    );
}

fn filled(output: &crate::native::FrameOutput, fill: Color32) -> bool {
    let mut shapes = output.main().shapes().into_iter();
    shapes.any(|shape| matches!(shape, crate::native::Shape::Rect { color, .. } if color == fill))
}
