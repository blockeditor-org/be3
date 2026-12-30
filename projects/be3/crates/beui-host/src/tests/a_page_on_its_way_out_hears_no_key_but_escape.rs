use super::*;
use crate::reactive::*;
use crate::styled::{BackSlide, Button};
use beui::BackGesture;

/// What has the focus in it keeps it, as a field does that stays over the pages.
#[test]
fn a_page_on_its_way_out_hears_no_key_but_escape() {
    let _root = RootScope::new();
    let (pressed, escaped) = (create_signal(0), create_signal(0));
    let document = build_node(move || {
        on_key(
            KeyAt::Window,
            KeyPhase::Bubble,
            KeyReveal::Nothing,
            move |event| {
                let escape = event.key() == Key::Escape;
                escaped.update(|n| *n += usize::from(escape));
                escape
            },
        );
        view! {
            <BackSlide
                behind={move || view! {
                    <Button label="Beneath" on_click={move || ()} />
                }}
            >
                <Button
                    label="Over"
                    @test_id="over"
                    on_click={move || pressed.update(|n| *n += 1)}
                />
            </BackSlide>
        }
    });
    let mut harness = Harness::sized(document, vec2(390.0, 600.0));
    harness.settle();
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(pressed.get_untracked(), 1, "at rest it is pressed");
    let focused = harness.document().input().focused();
    assert!(focused.is_some());

    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    harness.frame(Vec::new());
    assert!(harness.top_of("over").is_some(), "it slides");
    for key in [Key::Enter, Key::Space, Key::Tab, Key::Escape] {
        harness.key(key, Modifiers::NONE);
    }
    assert!(harness.top_of("over").is_some(), "it slides still");
    assert_eq!((pressed.get_untracked(), escaped.get_untracked()), (1, 2));
    assert_eq!(harness.document().input().focused(), focused);
}
